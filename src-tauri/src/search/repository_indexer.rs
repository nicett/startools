use serde_json::json;

use crate::{
    domain::{Repository, TaskKind},
    error::{AppError, AppResult},
    search::{VectorDocumentInput, VectorDocumentKind, VectorStore, VectorUpsert},
    storage::{Db, NewTask},
};

pub async fn enqueue_repository_vector_index_if_needed(
    db: &Db,
    repository_id: i64,
) -> AppResult<bool> {
    let repository = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let Some(analysis) = db.get_repo_analysis(repository_id).await? else {
        return Ok(false);
    };

    if db
        .has_active_repository_task(TaskKind::BuildRepoVectorIndex, repository_id)
        .await?
    {
        return Ok(false);
    }

    let vector_doc_id = repository_vector_doc_id(repository_id);
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    if has_current_repository_vector_document(db, repository_id, &vector_doc_id, &source_text)
        .await?
    {
        return Ok(false);
    }

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({ "repository_id": repository_id }),
    })
    .await?;

    Ok(true)
}

pub async fn build_repository_vector_index<V: VectorStore + ?Sized>(
    db: &Db,
    vector_store: &V,
    repository_id: i64,
) -> AppResult<()> {
    let repository = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let analysis = db.get_repo_analysis(repository_id).await?.ok_or_else(|| {
        AppError::Storage(format!(
            "repository {repository_id} has no saved analysis for vector indexing"
        ))
    })?;

    let vector_doc_id = repository_vector_doc_id(repository_id);
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    if has_current_repository_vector_document(db, repository_id, &vector_doc_id, &source_text)
        .await?
    {
        return Ok(());
    }

    vector_store
        .upsert_text(VectorUpsert {
            vector_doc_id: vector_doc_id.clone(),
            text: source_text.clone(),
            entity_type: "repository".to_string(),
            entity_id: repository_id,
            document_kind: VectorDocumentKind::RepoAnalysisSummary.as_str().to_string(),
        })
        .await?;

    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: repository_id,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id,
        source_text,
    })
    .await?;

    Ok(())
}

pub fn repository_vector_doc_id(repository_id: i64) -> String {
    format!(
        "repository:{repository_id}:{}",
        VectorDocumentKind::RepoAnalysisSummary.as_str()
    )
}

pub fn repository_id_from_vector_doc_id(vector_doc_id: &str) -> Option<i64> {
    let mut parts = vector_doc_id.split(':');
    let entity_type = parts.next()?;
    let entity_id = parts.next()?.parse::<i64>().ok()?;
    let document_kind = parts.next()?;

    (entity_type == "repository"
        && document_kind == VectorDocumentKind::RepoAnalysisSummary.as_str())
    .then_some(entity_id)
}

pub fn repository_vector_source_text(repository: &Repository, summary: &str) -> String {
    let mut lines = vec![format!("Repository: {}", repository.full_name)];

    if let Some(description) = repository
        .description
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        lines.push(format!("Description: {description}"));
    }

    if let Some(primary_language) = repository
        .language
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        lines.push(format!("Primary language: {primary_language}"));
    }

    if !repository.topics.is_empty() {
        lines.push(format!("Topics: {}", repository.topics.join(", ")));
    }

    let summary = summary.trim();
    if !summary.is_empty() {
        lines.push(format!("AI summary: {summary}"));
    }

    lines.join("\n")
}

async fn has_current_repository_vector_document(
    db: &Db,
    repository_id: i64,
    vector_doc_id: &str,
    source_text: &str,
) -> AppResult<bool> {
    let existing = db
        .vector_documents_for_entity("repository", repository_id)
        .await?;
    Ok(existing.iter().any(|document| {
        document.document_kind == VectorDocumentKind::RepoAnalysisSummary
            && document.vector_doc_id == vector_doc_id
            && document.source_text == source_text
    }))
}
