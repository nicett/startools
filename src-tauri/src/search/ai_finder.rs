use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, AppResult},
    search::{
        repository_indexer::repository_scope_from_vector_doc_id, VectorSearchHit, VectorStore,
    },
    storage::{
        repositories::{RepositoryBrowseRow, RepositoryListInput},
        Db,
    },
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderInput {
    pub query: String,
    #[serde(alias = "clarificationAnswer")]
    pub clarification_answer: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderPayload {
    pub search_mode: String,
    pub candidates: Vec<AiFinderCandidatePayload>,
    #[serde(default)]
    pub primary_path_locale: Option<String>,
    #[serde(default)]
    pub query_expansion_used: bool,
    #[serde(default)]
    pub expanded_query: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderCandidatePayload {
    pub id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub topics: Vec<String>,
    pub starred_at: Option<String>,
    pub pushed_at: Option<String>,
    pub archived: bool,
    pub analysis_status: String,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub ai_summary_snippet: Option<String>,
    pub primary_reason: String,
    pub reason_groups: Vec<AiFinderReasonGroupPayload>,
    pub score: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderReasonGroupPayload {
    pub kind: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone)]
struct CandidateScore {
    score: i64,
    reasons: Vec<ReasonFact>,
}

#[derive(Debug, Clone)]
struct ReasonFact {
    kind: ReasonKind,
    message: String,
    weight: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ReasonKind {
    Activity,
    Metadata,
    Semantic,
    Summary,
    Topic,
}

impl ReasonKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Activity => "activity",
            Self::Metadata => "metadata",
            Self::Semantic => "semantic",
            Self::Summary => "summary",
            Self::Topic => "topic",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Activity => "Activity signal",
            Self::Metadata => "Description match",
            Self::Semantic => "Semantic match",
            Self::Summary => "Summary match",
            Self::Topic => "Topic match",
        }
    }
}

pub async fn run_ai_finder_payload(db: &Db, input: AiFinderInput) -> AppResult<AiFinderPayload> {
    run_ai_finder_payload_with_vector_store(db, input, None).await
}

pub async fn run_ai_finder_payload_with_vector_store(
    db: &Db,
    input: AiFinderInput,
    vector_store: Option<&dyn VectorStore>,
) -> AppResult<AiFinderPayload> {
    let query = input.query.trim();
    let search_mode = if vector_store.is_some() {
        "semantic"
    } else {
        "basic"
    };
    if query.is_empty() {
        return Ok(empty_ai_finder_payload(&input, search_mode));
    }

    let Some(account_id) = account_id_for_ai_finder(db).await? else {
        return Ok(empty_ai_finder_payload(&input, search_mode));
    };
    run_ai_finder_payload_for_account(db, account_id, input, vector_store).await
}

async fn account_id_for_ai_finder(db: &Db) -> AppResult<Option<i64>> {
    if let Some(account) = db.current_account().await? {
        return Ok(Some(account.id));
    }

    let rows = sqlx::query_as::<_, (i64,)>(
        r#"SELECT account_id
        FROM repositories
        WHERE is_starred = 1
        GROUP BY account_id
        ORDER BY account_id ASC
        LIMIT 2"#,
    )
    .fetch_all(db.pool())
    .await
    .map_err(|err| AppError::Storage(format!("infer AI finder account id: {err}")))?;

    Ok(if rows.len() == 1 {
        Some(rows[0].0)
    } else {
        None
    })
}

pub async fn run_ai_finder_payload_for_account(
    db: &Db,
    account_id: i64,
    input: AiFinderInput,
    vector_store: Option<&dyn VectorStore>,
) -> AppResult<AiFinderPayload> {
    let query = input.query.trim();
    let primary_path_locale = effective_primary_locale(query, input.locale.as_deref());
    let search_mode = if vector_store.is_some() {
        "semantic"
    } else {
        "basic"
    };
    if query.is_empty() {
        return Ok(AiFinderPayload {
            search_mode: search_mode.to_string(),
            candidates: vec![],
            primary_path_locale,
            query_expansion_used: false,
            expanded_query: None,
        });
    }

    let rows = db
        .list_repositories(account_id, &RepositoryListInput::default())
        .await?;
    let semantic_matches = if let Some(vector_store) = vector_store {
        load_semantic_matches(&rows, vector_store, account_id, query).await?
    } else {
        HashMap::new()
    };
    let mut query_expansion_used = false;
    let mut expanded_query = None;
    let mut candidates = rank_candidates(&rows, query, &semantic_matches);

    if should_try_query_expansion(query, &candidates) || should_run_bilingual_expansion(query) {
        if let Some(expansion) = english_expansion_for_query(query) {
            let expanded_matches = if let Some(vector_store) = vector_store {
                load_semantic_matches(&rows, vector_store, account_id, &expansion).await?
            } else {
                HashMap::new()
            };
            let mut expanded_candidates = rank_candidates(&rows, &expansion, &expanded_matches);
            if vector_store.is_some() {
                expanded_candidates
                    .retain(|candidate| expanded_matches.contains_key(&candidate.id));
            }
            if !expanded_candidates.is_empty() {
                query_expansion_used = true;
                expanded_query = Some(expansion);
                candidates = merge_candidates(candidates, expanded_candidates);
            }
        }
    }

    Ok(AiFinderPayload {
        search_mode: search_mode.to_string(),
        candidates,
        primary_path_locale,
        query_expansion_used,
        expanded_query,
    })
}

fn empty_ai_finder_payload(input: &AiFinderInput, search_mode: &str) -> AiFinderPayload {
    AiFinderPayload {
        search_mode: search_mode.to_string(),
        candidates: vec![],
        primary_path_locale: effective_primary_locale(input.query.trim(), input.locale.as_deref()),
        query_expansion_used: false,
        expanded_query: None,
    }
}

fn effective_primary_locale(query: &str, locale: Option<&str>) -> Option<String> {
    if query.trim().is_empty() {
        return None;
    }

    if contains_cjk(query) {
        return Some("zh-CN".to_string());
    }

    if is_obvious_english_query(query) {
        return Some("en".to_string());
    }

    let locale = locale.unwrap_or_default().trim();
    if !locale.is_empty() {
        Some(locale.to_string())
    } else {
        Some("en".to_string())
    }
}

fn should_try_query_expansion(query: &str, candidates: &[AiFinderCandidatePayload]) -> bool {
    if !contains_cjk(query) {
        return false;
    }

    let query_profile = profile_text(query);
    let top_score = candidates
        .first()
        .map(|candidate| candidate.score)
        .unwrap_or(0);

    candidates.is_empty() || top_score < 18 || (query_profile.terms.len() <= 1 && top_score < 30)
}

fn should_run_bilingual_expansion(query: &str) -> bool {
    contains_cjk(query) && english_expansion_for_query(query).is_some()
}

fn contains_cjk(value: &str) -> bool {
    value.chars().any(|ch| {
        ('\u{4e00}'..='\u{9fff}').contains(&ch) || ('\u{3400}'..='\u{4dbf}').contains(&ch)
    })
}

fn is_obvious_english_query(value: &str) -> bool {
    let mut has_ascii_letter = false;

    for ch in value.chars() {
        if ch.is_ascii_alphabetic() {
            has_ascii_letter = true;
        } else if ch.is_alphabetic() {
            return false;
        }
    }

    has_ascii_letter
}

fn english_expansion_for_query(query: &str) -> Option<String> {
    if !contains_cjk(query) {
        return None;
    }

    let lowered = query.to_lowercase();
    let mut terms = Vec::<&str>::new();

    if query.contains("\u{65e0}\u{6846}\u{67b6}")
        || query.contains("\u{6846}\u{67b6}\u{65e0}\u{5173}")
    {
        terms.push("framework");
        terms.push("agnostic");
    } else if query.contains("\u{6846}\u{67b6}") {
        terms.push("framework");
    }
    if lowered.contains("ui") || query.contains("\u{754c}\u{9762}") {
        terms.push("ui");
    }
    if query.contains("\u{539f}\u{8bed}") {
        terms.push("primitives");
    }
    if query.contains("\u{7ec4}\u{4ef6}") {
        terms.push("primitives");
        terms.push("components");
    }
    if query.contains("\u{684c}\u{9762}") {
        terms.push("desktop");
        terms.push("application");
    }
    if lowered.contains("rust") {
        terms.push("rust");
    }

    if terms.is_empty() {
        return None;
    }

    let mut unique_terms = Vec::<&str>::new();
    for term in terms {
        if !unique_terms.contains(&term) {
            unique_terms.push(term);
        }
    }

    Some(unique_terms.join(" "))
}

fn rank_candidates(
    rows: &[RepositoryBrowseRow],
    query: &str,
    semantic_matches: &HashMap<i64, SemanticMatch>,
) -> Vec<AiFinderCandidatePayload> {
    let query_profile = profile_text(query);

    let mut candidates = rows
        .iter()
        .filter_map(|row| {
            let score = score_candidate(row, &query_profile, semantic_matches.get(&row.id));
            (score.score > 0).then(|| AiFinderCandidatePayload {
                id: row.id,
                full_name: row.full_name.clone(),
                description: row.description.clone(),
                primary_language: row.primary_language.clone(),
                topics: row.topics.clone(),
                starred_at: row.starred_at.clone(),
                pushed_at: row.pushed_at.clone(),
                archived: row.archived,
                analysis_status: row.analysis_status.clone(),
                quality_score: row.quality_score,
                risk_level: row.risk_level.clone(),
                ai_summary_snippet: row.ai_summary_snippet.clone(),
                primary_reason: primary_reason(&score.reasons),
                reason_groups: build_reason_groups(&score.reasons),
                score: score.score,
            })
        })
        .collect::<Vec<_>>();

    sort_candidates(&mut candidates);

    candidates
}

fn merge_candidates(
    primary_candidates: Vec<AiFinderCandidatePayload>,
    enhancement_candidates: Vec<AiFinderCandidatePayload>,
) -> Vec<AiFinderCandidatePayload> {
    let mut merged = Vec::with_capacity(primary_candidates.len() + enhancement_candidates.len());
    let mut index_by_id = HashMap::new();

    for candidate in primary_candidates
        .into_iter()
        .chain(enhancement_candidates.into_iter())
    {
        if let Some(existing_index) = index_by_id.get(&candidate.id).copied() {
            let existing = &mut merged[existing_index];
            merge_candidate(existing, candidate);
        } else {
            index_by_id.insert(candidate.id, merged.len());
            merged.push(candidate);
        }
    }

    sort_candidates(&mut merged);

    merged
}

fn merge_candidate(existing: &mut AiFinderCandidatePayload, incoming: AiFinderCandidatePayload) {
    let incoming_is_stronger = incoming.score > existing.score;

    if incoming_is_stronger {
        existing.primary_reason = incoming.primary_reason.clone();
    }
    existing.score = existing.score.max(incoming.score);

    for group in incoming.reason_groups {
        if let Some(existing_group) = existing
            .reason_groups
            .iter_mut()
            .find(|existing_group| existing_group.kind == group.kind)
        {
            for reason in group.reasons {
                if !existing_group.reasons.contains(&reason) {
                    existing_group.reasons.push(reason);
                }
            }
        } else {
            existing.reason_groups.push(group);
        }
    }
}

fn sort_candidates(candidates: &mut [AiFinderCandidatePayload]) {
    candidates.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| right.starred_at.cmp(&left.starred_at))
            .then_with(|| right.pushed_at.cmp(&left.pushed_at))
            .then_with(|| left.full_name.cmp(&right.full_name))
            .then_with(|| left.id.cmp(&right.id))
    });
}

fn score_candidate(
    row: &RepositoryBrowseRow,
    query: &NormalizedText,
    semantic_match: Option<&SemanticMatch>,
) -> CandidateScore {
    let mut score = 0_i64;
    let mut reasons = Vec::new();
    let fields = CandidateFields::from(row);

    if let Some(semantic_match) = semantic_match {
        score += semantic_match.score;
        reasons.push(ReasonFact {
            kind: ReasonKind::Semantic,
            message: semantic_match.reason.clone(),
            weight: semantic_match.score,
        });
    }

    for term in query.terms.iter() {
        score += score_text_field_match(
            &fields.full_name,
            term,
            6,
            ReasonKind::Metadata,
            format!("full name mentions '{term}'"),
            &mut reasons,
        );
        score += score_text_field_match(
            &fields.description,
            term,
            4,
            ReasonKind::Metadata,
            format!("description mentions '{term}'"),
            &mut reasons,
        );
        score += score_text_field_match(
            &fields.summary_snippet,
            term,
            5,
            ReasonKind::Summary,
            format!("saved AI summary mentions '{term}'"),
            &mut reasons,
        );
        score += score_text_field_match(
            &fields.primary_language,
            term,
            10,
            ReasonKind::Metadata,
            format!("primary language matches '{term}'"),
            &mut reasons,
        );
        score += score_topic_match(
            &fields.topics,
            term,
            7,
            ReasonKind::Topic,
            format!("topics include '{term}'"),
            &mut reasons,
        );
    }

    if query.contains_any(&["ui", "library"]) && fields.looks_like_ui_library() {
        score += 8;
        reasons.push(ReasonFact {
            kind: ReasonKind::Metadata,
            message: "matches the UI library shape in the repository metadata".to_string(),
            weight: 8,
        });
    }

    if query.contains_any(&["active", "maintained", "updated", "recent"])
        && row
            .pushed_at
            .as_deref()
            .is_some_and(|value| !value.is_empty())
    {
        score += 4;
        reasons.push(ReasonFact {
            kind: ReasonKind::Activity,
            message: "recent activity metadata is available".to_string(),
            weight: 4,
        });
    }

    if row.quality_score.is_some() && score > 0 {
        score += 1;
        reasons.push(ReasonFact {
            kind: ReasonKind::Summary,
            message: "saved AI analysis is available".to_string(),
            weight: 1,
        });
    }

    dedupe_reasons(&mut reasons);

    CandidateScore { score, reasons }
}

fn score_text_field_match(
    field_value: &str,
    term: &str,
    weight: i64,
    kind: ReasonKind,
    reason: String,
    reasons: &mut Vec<ReasonFact>,
) -> i64 {
    if field_value.contains(term) {
        reasons.push(ReasonFact {
            kind,
            message: reason,
            weight,
        });
        weight
    } else {
        0
    }
}

fn score_topic_match(
    topics: &[String],
    term: &str,
    weight: i64,
    kind: ReasonKind,
    reason: String,
    reasons: &mut Vec<ReasonFact>,
) -> i64 {
    if topics.iter().any(|topic| topic == term) {
        reasons.push(ReasonFact {
            kind,
            message: reason,
            weight,
        });
        weight
    } else {
        0
    }
}

fn dedupe_reasons(reasons: &mut Vec<ReasonFact>) {
    let mut seen = BTreeSet::new();
    reasons
        .retain(|reason| seen.insert((reason.kind.as_str().to_string(), reason.message.clone())));
}

#[derive(Debug, Clone)]
struct NormalizedText {
    normalized: String,
    terms: Vec<String>,
}

impl NormalizedText {
    fn contains_any(&self, terms: &[&str]) -> bool {
        terms.iter().any(|term| self.normalized.contains(term))
    }
}

fn profile_text(value: &str) -> NormalizedText {
    let normalized = value.trim().to_lowercase().replace(['-', '_'], " ");
    let mut terms = normalized
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .map(str::trim)
        .filter(|term| is_meaningful_token(term))
        .filter(|term| !is_stop_word(term))
        .map(str::to_string)
        .collect::<Vec<_>>();
    terms.sort();
    terms.dedup();

    NormalizedText { normalized, terms }
}

fn is_stop_word(term: &str) -> bool {
    matches!(
        term,
        "a" | "an"
            | "and"
            | "dont"
            | "don"
            | "know"
            | "idk"
            | "i"
            | "im"
            | "or"
            | "the"
            | "for"
            | "to"
            | "of"
            | "with"
            | "is"
            | "it"
            | "this"
            | "that"
            | "was"
            | "are"
            | "be"
            | "in"
            | "on"
            | "at"
            | "from"
            | "by"
            | "maybe"
            | "unsure"
            | "unknown"
            | "not"
            | "sure"
            | "please"
            | "help"
            | "looking"
            | "find"
            | "search"
            | "want"
    )
}

fn is_meaningful_token(term: &str) -> bool {
    term.len() >= 2
}

#[derive(Debug, Clone)]
struct CandidateFields {
    full_name: String,
    description: String,
    primary_language: String,
    topics: Vec<String>,
    summary_snippet: String,
}

impl CandidateFields {
    fn from(row: &RepositoryBrowseRow) -> Self {
        Self {
            full_name: row.full_name.to_lowercase(),
            description: row
                .description
                .as_deref()
                .unwrap_or_default()
                .to_lowercase(),
            primary_language: row
                .primary_language
                .as_deref()
                .unwrap_or_default()
                .to_lowercase(),
            topics: row
                .topics
                .iter()
                .map(|topic| topic.to_lowercase())
                .collect::<Vec<_>>(),
            summary_snippet: row
                .ai_summary_snippet
                .as_deref()
                .unwrap_or_default()
                .to_lowercase(),
        }
    }

    fn looks_like_ui_library(&self) -> bool {
        self.description.contains("ui")
            || self.description.contains("library")
            || self.description.contains("component")
            || self.summary_snippet.contains("ui")
            || self.summary_snippet.contains("library")
            || self.summary_snippet.contains("component")
            || self
                .topics
                .iter()
                .any(|topic| topic.contains("ui") || topic.contains("component"))
    }
}

#[derive(Debug, Clone)]
struct SemanticMatch {
    score: i64,
    reason: String,
}

fn primary_reason(reasons: &[ReasonFact]) -> String {
    reasons
        .iter()
        .max_by(|left, right| {
            left.weight
                .cmp(&right.weight)
                .then_with(|| left.kind.cmp(&right.kind))
        })
        .map(|reason| format!("{}: {}", reason.kind.label(), reason.message))
        .unwrap_or_else(|| {
            "Metadata match: repository metadata looks related to your query".to_string()
        })
}

fn build_reason_groups(reasons: &[ReasonFact]) -> Vec<AiFinderReasonGroupPayload> {
    let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for reason in reasons {
        grouped
            .entry(reason.kind.as_str().to_string())
            .or_default()
            .push(reason.message.clone());
    }

    grouped
        .into_iter()
        .map(|(kind, reasons)| AiFinderReasonGroupPayload { kind, reasons })
        .collect()
}

async fn load_semantic_matches(
    rows: &[RepositoryBrowseRow],
    vector_store: &dyn VectorStore,
    active_account_id: i64,
    query: &str,
) -> AppResult<HashMap<i64, SemanticMatch>> {
    if rows.is_empty() || query.trim().is_empty() {
        return Ok(HashMap::new());
    }

    let allowed_repository_ids = rows.iter().map(|row| row.id).collect::<BTreeSet<_>>();
    let hits = vector_store
        .search(query, semantic_search_fetch_limit(rows.len()))
        .await?;
    Ok(semantic_matches_from_hits(
        &hits,
        active_account_id,
        &allowed_repository_ids,
    ))
}

fn semantic_search_fetch_limit(candidate_count: usize) -> usize {
    candidate_count.saturating_mul(5).clamp(25, 100)
}

fn semantic_matches_from_hits(
    hits: &[VectorSearchHit],
    active_account_id: i64,
    allowed_repository_ids: &BTreeSet<i64>,
) -> HashMap<i64, SemanticMatch> {
    let mut matches = HashMap::new();

    for hit in hits {
        let Some((hit_account_id, repository_id)) =
            repository_scope_from_vector_doc_id(&hit.vector_doc_id)
        else {
            continue;
        };
        let allowed_hit = match hit_account_id {
            Some(hit_account_id) => {
                hit_account_id == active_account_id
                    && allowed_repository_ids.contains(&repository_id)
            }
            None => allowed_repository_ids.contains(&repository_id),
        };
        if !allowed_hit {
            continue;
        }
        let semantic_match = SemanticMatch {
            score: semantic_hit_score(hit.score),
            reason: semantic_hit_reason(hit.score),
        };
        matches
            .entry(repository_id)
            .and_modify(|current: &mut SemanticMatch| {
                if semantic_match.score > current.score {
                    *current = semantic_match.clone();
                }
            })
            .or_insert(semantic_match);
    }

    matches
}

fn semantic_hit_score(score: Option<f32>) -> i64 {
    match score {
        Some(score) if score.is_finite() => ((score.clamp(0.0, 1.0) * 40.0).round() as i64).max(18),
        _ => 24,
    }
}

fn semantic_hit_reason(score: Option<f32>) -> String {
    match score {
        Some(score) if score.is_finite() => format!(
            "semantic match from saved repository profile ({:.0}%)",
            score.clamp(0.0, 1.0) * 100.0
        ),
        _ => "semantic match from saved repository profile".to_string(),
    }
}
