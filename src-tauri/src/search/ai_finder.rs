use std::collections::HashMap;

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
    pub needs_clarification: bool,
    pub clarification_question: Option<String>,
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
    pub match_reasons: Vec<String>,
    pub score: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orientation {
    ReactOriented,
    FrameworkAgnostic,
}

#[derive(Debug, Clone)]
struct CandidateScore {
    score: i64,
    reasons: Vec<String>,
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
    if query.is_empty() {
        return Ok(AiFinderPayload {
            needs_clarification: false,
            clarification_question: None,
            candidates: vec![],
        });
    }

    let clarification_answer = meaningful_text(input.clarification_answer.as_deref());

    if clarification_answer.is_none() && should_ask_for_clarification(query) {
        return Ok(AiFinderPayload {
            needs_clarification: true,
            clarification_question: Some(
                "Do you remember whether it was React-oriented or framework-agnostic?".to_string(),
            ),
            candidates: vec![],
        });
    }

    let Some(account) = db.current_account().await? else {
        return Ok(AiFinderPayload {
            needs_clarification: false,
            clarification_question: None,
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
    let candidates = rank_candidates(&rows, query, clarification_answer, &semantic_matches);

    Ok(AiFinderPayload {
        needs_clarification: false,
        clarification_question: None,
        candidates,
    })
}

fn rank_candidates(
    rows: &[RepositoryBrowseRow],
    query: &str,
    clarification_answer: Option<&str>,
    semantic_matches: &HashMap<i64, SemanticMatch>,
) -> Vec<AiFinderCandidatePayload> {
    let query_profile = profile_text(query);
    let answer_profile = clarification_answer.map(profile_text);
    let orientation = clarification_answer.and_then(parse_orientation);

    let mut candidates = rows
        .iter()
        .filter_map(|row| {
            let score = score_candidate(
                row,
                &query_profile,
                answer_profile.as_ref(),
                orientation,
                semantic_matches.get(&row.id),
            );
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
                match_reasons: score.reasons,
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
    clarification_answer: Option<&NormalizedText>,
    orientation: Option<Orientation>,
    semantic_match: Option<&SemanticMatch>,
) -> CandidateScore {
    let mut score = 0_i64;
    let mut reasons = Vec::new();
    let fields = CandidateFields::from(row);

    if let Some(semantic_match) = semantic_match {
        score += semantic_match.score;
        reasons.push(semantic_match.reason.clone());
    }

    for term in query.terms.iter() {
        score += score_text_field_match(
            &fields.full_name,
            term,
            6,
            format!("full name mentions '{term}'"),
            &mut reasons,
        );
        score += score_text_field_match(
            &fields.description,
            term,
            4,
            format!("description mentions '{term}'"),
            &mut reasons,
        );
        score += score_text_field_match(
            &fields.summary_snippet,
            term,
            5,
            format!("saved AI summary mentions '{term}'"),
            &mut reasons,
        );
        score += score_text_field_match(
            &fields.primary_language,
            term,
            10,
            format!("primary language matches '{term}'"),
            &mut reasons,
        );
        score += score_topic_match(
            &fields.topics,
            term,
            7,
            format!("topics include '{term}'"),
            &mut reasons,
        );
    }

    if query.contains_any(&["ui", "library"]) && fields.looks_like_ui_library() {
        score += 8;
        reasons.push("matches the UI library shape in the repository metadata".to_string());
    }

    if let Some(answer) = clarification_answer {
        if answer.contains_any(&["react"]) && fields.matches_react_orientation() {
            score += 16;
            reasons.push("clarification answer points to React-oriented projects".to_string());
        }

        if answer.contains_any(&["framework", "agnostic", "headless"])
            && fields.matches_framework_agnostic_orientation()
        {
            score += 16;
            reasons.push("clarification answer points to framework-agnostic projects".to_string());
        }

        for term in answer.terms.iter() {
            score += score_text_field_match(
                &fields.full_name,
                term,
                8,
                format!("full name matches clarification term '{term}'"),
                &mut reasons,
            );
            score += score_text_field_match(
                &fields.description,
                term,
                6,
                format!("description matches clarification term '{term}'"),
                &mut reasons,
            );
            score += score_text_field_match(
                &fields.summary_snippet,
                term,
                6,
                format!("saved AI summary matches clarification term '{term}'"),
                &mut reasons,
            );
            score += score_text_field_match(
                &fields.primary_language,
                term,
                8,
                format!("primary language matches clarification term '{term}'"),
                &mut reasons,
            );
            score += score_topic_match(
                &fields.topics,
                term,
                8,
                format!("topics include clarification term '{term}'"),
                &mut reasons,
            );
        }
    }

    if let Some(orientation) = orientation {
        match orientation {
            Orientation::ReactOriented if fields.matches_react_orientation() => {
                score += 12;
                reasons.push("clarification answer indicates React-oriented work".to_string());
            }
            Orientation::FrameworkAgnostic if fields.matches_framework_agnostic_orientation() => {
                score += 12;
                reasons.push("clarification answer indicates framework-agnostic work".to_string());
            }
            _ => {}
        }
    }

    if row.quality_score.is_some() && score > 0 {
        score += 1;
        reasons.push("saved AI analysis is available".to_string());
    }

    dedupe_reasons(&mut reasons);

    CandidateScore { score, reasons }
}

fn score_text_field_match(
    field_value: &str,
    term: &str,
    weight: i64,
    reason: String,
    reasons: &mut Vec<String>,
) -> i64 {
    if field_value.contains(term) {
        reasons.push(reason);
        weight
    } else {
        0
    }
}

fn score_topic_match(
    topics: &[String],
    term: &str,
    weight: i64,
    reason: String,
    reasons: &mut Vec<String>,
) -> i64 {
    if topics.iter().any(|topic| topic == term) {
        reasons.push(reason);
        weight
    } else {
        0
    }
}

fn should_ask_for_clarification(query: &str) -> bool {
    let normalized = profile_text(query);
    let looks_broad_ui_query = normalized.contains("ui library")
        || normalized.contains("component library")
        || normalized.contains("frontend library")
        || normalized.contains("ui toolkit")
        || normalized.contains("design system")
        || (normalized.contains("library") && normalized.contains("ui"))
        || (normalized.contains("library") && normalized.contains("component"));

    looks_broad_ui_query
}

fn parse_orientation(answer: &str) -> Option<Orientation> {
    let normalized = profile_text(answer);
    if normalized.contains("react") {
        Some(Orientation::ReactOriented)
    } else if normalized.contains("framework agnostic")
        || normalized.contains("framework-agnostic")
        || normalized.contains("agnostic")
        || normalized.contains("headless")
        || normalized.contains("frameworkless")
    {
        Some(Orientation::FrameworkAgnostic)
    } else {
        None
    }
}

fn dedupe_reasons(reasons: &mut Vec<String>) {
    let mut seen = std::collections::BTreeSet::new();
    reasons.retain(|reason| seen.insert(reason.clone()));
}

#[derive(Debug, Clone)]
struct NormalizedText {
    normalized: String,
    terms: Vec<String>,
}

impl NormalizedText {
    fn contains(&self, term: &str) -> bool {
        self.normalized.contains(term)
    }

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

fn meaningful_text(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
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

    fn matches_react_orientation(&self) -> bool {
        self.full_name.contains("react")
            || self.description.contains("react")
            || self.summary_snippet.contains("react")
            || self.topics.iter().any(|topic| topic.contains("react"))
    }

    fn matches_framework_agnostic_orientation(&self) -> bool {
        self.description.contains("framework agnostic")
            || self.description.contains("framework-agnostic")
            || self.description.contains("headless")
            || self.description.contains("frameworkless")
            || self.summary_snippet.contains("framework agnostic")
            || self.summary_snippet.contains("framework-agnostic")
            || self.summary_snippet.contains("headless")
            || self.summary_snippet.contains("frameworkless")
    }
}

#[derive(Debug, Clone)]
struct SemanticMatch {
    score: i64,
    reason: String,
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
