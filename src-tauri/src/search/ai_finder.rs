use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::{
    error::AppResult,
    search::{VectorDocumentInput, VectorDocumentKind, VectorSearchHit, VectorStore, VectorUpsert},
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderPayload {
    pub search_mode: String,
    pub candidates: Vec<AiFinderCandidatePayload>,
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
        return Ok(AiFinderPayload {
            search_mode: search_mode.to_string(),
            candidates: vec![],
        });
    }

    let Some(account) = db.current_account().await? else {
        return Ok(AiFinderPayload {
            search_mode: search_mode.to_string(),
            candidates: vec![],
        });
    };
    let rows = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await?;
    let semantic_matches = if let Some(vector_store) = vector_store {
        load_semantic_matches(db, &rows, vector_store, query).await?
    } else {
        HashMap::new()
    };
    let candidates = rank_candidates(&rows, query, &semantic_matches);

    Ok(AiFinderPayload {
        search_mode: search_mode.to_string(),
        candidates,
    })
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

    candidates.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| right.starred_at.cmp(&left.starred_at))
            .then_with(|| right.pushed_at.cmp(&left.pushed_at))
            .then_with(|| left.full_name.cmp(&right.full_name))
            .then_with(|| left.id.cmp(&right.id))
    });

    candidates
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
        && row.pushed_at.as_deref().is_some_and(|value| !value.is_empty())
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
    reasons.retain(|reason| seen.insert((reason.kind.as_str().to_string(), reason.message.clone())));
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
        .unwrap_or_else(|| "Metadata match: repository metadata looks related to your query".to_string())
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
    db: &Db,
    rows: &[RepositoryBrowseRow],
    vector_store: &dyn VectorStore,
    query: &str,
) -> AppResult<HashMap<i64, SemanticMatch>> {
    if rows.is_empty() || query.trim().is_empty() {
        return Ok(HashMap::new());
    }

    ensure_repository_vector_documents(db, rows, vector_store).await?;
    let hits = vector_store.search(query, rows.len().min(20)).await?;
    Ok(semantic_matches_from_hits(&hits))
}

async fn ensure_repository_vector_documents(
    db: &Db,
    rows: &[RepositoryBrowseRow],
    vector_store: &dyn VectorStore,
) -> AppResult<()> {
    for row in rows {
        let vector_doc_id = repository_vector_doc_id(row.id);
        let source_text = repository_vector_source_text(row);
        let existing = db.vector_documents_for_entity("repository", row.id).await?;
        let already_indexed = existing.iter().any(|document| {
            document.document_kind == VectorDocumentKind::RepoAnalysisSummary
                && document.vector_doc_id == vector_doc_id
                && document.source_text == source_text
        });

        if already_indexed {
            continue;
        }

        vector_store
            .upsert_text(VectorUpsert {
                vector_doc_id: vector_doc_id.clone(),
                text: source_text.clone(),
                entity_type: "repository".to_string(),
                entity_id: row.id,
                document_kind: VectorDocumentKind::RepoAnalysisSummary.as_str().to_string(),
            })
            .await?;

        db.upsert_vector_document(VectorDocumentInput {
            entity_type: "repository".to_string(),
            entity_id: row.id,
            document_kind: VectorDocumentKind::RepoAnalysisSummary,
            vector_doc_id,
            source_text,
        })
        .await?;
    }

    Ok(())
}

fn semantic_matches_from_hits(hits: &[VectorSearchHit]) -> HashMap<i64, SemanticMatch> {
    let mut matches = HashMap::new();

    for hit in hits {
        let Some(repository_id) = repository_id_from_vector_doc_id(&hit.vector_doc_id) else {
            continue;
        };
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

fn repository_vector_doc_id(repository_id: i64) -> String {
    format!(
        "repository:{repository_id}:{}",
        VectorDocumentKind::RepoAnalysisSummary.as_str()
    )
}

fn repository_id_from_vector_doc_id(vector_doc_id: &str) -> Option<i64> {
    let mut parts = vector_doc_id.split(':');
    let entity_type = parts.next()?;
    let entity_id = parts.next()?.parse::<i64>().ok()?;
    let document_kind = parts.next()?;

    (entity_type == "repository"
        && document_kind == VectorDocumentKind::RepoAnalysisSummary.as_str())
    .then_some(entity_id)
}

fn repository_vector_source_text(row: &RepositoryBrowseRow) -> String {
    let mut lines = vec![format!("Repository: {}", row.full_name)];

    if let Some(description) = row
        .description
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        lines.push(format!("Description: {description}"));
    }

    if let Some(primary_language) = row
        .primary_language
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        lines.push(format!("Primary language: {primary_language}"));
    }

    if !row.topics.is_empty() {
        lines.push(format!("Topics: {}", row.topics.join(", ")));
    }

    if let Some(summary) = row
        .ai_summary_snippet
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        lines.push(format!("AI summary: {summary}"));
    }

    lines.join("\n")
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
