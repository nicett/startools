use serde_json::json;

use crate::{
    domain::{Repository, TaskKind},
    error::{AppError, AppResult},
    search::{VectorDocumentInput, VectorDocumentKind, VectorStore, VectorUpsert},
    storage::{
        search::{RepoEmbeddingStatusInput, RepoEmbeddingStatusKind},
        Db, NewTask,
    },
};

pub async fn enqueue_repository_vector_index_if_needed(
    db: &Db,
    repository_id: i64,
) -> AppResult<bool> {
    enqueue_repository_vector_index(db, repository_id, false).await
}

pub async fn enqueue_repository_vector_index(
    db: &Db,
    repository_id: i64,
    force: bool,
) -> AppResult<bool> {
    enqueue_repository_vector_index_for_model(db, repository_id, "legacy", "legacy", force).await
}

pub async fn enqueue_repository_vector_index_for_model(
    db: &Db,
    repository_id: i64,
    provider: &str,
    model: &str,
    force: bool,
) -> AppResult<bool> {
    let repository = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let Some(analysis) = db.get_repo_analysis(repository_id).await? else {
        return Ok(false);
    };

    if !force
        && db
            .has_active_repository_task(TaskKind::BuildRepoVectorIndex, repository_id)
            .await?
    {
        return Ok(false);
    }

    let vector_doc_id =
        repository_vector_doc_id_for_model(repository.account_id, repository_id, provider, model);
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    let embedding_text_hash = repository_embedding_text_hash(&source_text);
    if !force {
        if let Some(status) = db
            .repo_embedding_status(repository_id, provider, model)
            .await?
        {
            if status.status == RepoEmbeddingStatusKind::Embedded
                && status.embedding_text_hash == embedding_text_hash
            {
                return Ok(false);
            }
        }
    }
    if !force
        && has_current_repository_vector_document(
            db,
            repository_id,
            &vector_doc_id,
            &source_text,
            provider,
            model,
        )
        .await?
    {
        mark_repo_embedding_embedded(
            db,
            repository_id,
            provider,
            model,
            embedding_text_hash,
            None,
        )
        .await?;
        return Ok(false);
    }

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": repository_id,
            "force": force,
            "embedding_provider": provider,
            "embedding_model": model,
        }),
    })
    .await?;

    Ok(true)
}

pub async fn build_repository_vector_index<V: VectorStore + ?Sized>(
    db: &Db,
    vector_store: &V,
    repository_id: i64,
) -> AppResult<()> {
    build_repository_vector_index_with_options(db, vector_store, repository_id, false).await
}

pub async fn build_repository_vector_index_with_options<V: VectorStore + ?Sized>(
    db: &Db,
    vector_store: &V,
    repository_id: i64,
    force: bool,
) -> AppResult<()> {
    build_repository_vector_index_for_model(
        db,
        vector_store,
        repository_id,
        "legacy",
        "legacy",
        force,
    )
    .await
}

pub async fn build_repository_vector_index_for_model<V: VectorStore + ?Sized>(
    db: &Db,
    vector_store: &V,
    repository_id: i64,
    provider: &str,
    model: &str,
    force: bool,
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

    let vector_doc_id =
        repository_vector_doc_id_for_model(repository.account_id, repository_id, provider, model);
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    let embedding_text_hash = repository_embedding_text_hash(&source_text);
    if !force {
        if let Some(status) = db
            .repo_embedding_status(repository_id, provider, model)
            .await?
        {
            if status.status == RepoEmbeddingStatusKind::Embedded
                && status.embedding_text_hash == embedding_text_hash
            {
                return Ok(());
            }
        }
    }
    if !force
        && has_current_repository_vector_document(
            db,
            repository_id,
            &vector_doc_id,
            &source_text,
            provider,
            model,
        )
        .await?
    {
        mark_repo_embedding_embedded(
            db,
            repository_id,
            provider,
            model,
            embedding_text_hash,
            None,
        )
        .await?;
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
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
    })
    .await?;

    mark_repo_embedding_embedded(
        db,
        repository_id,
        provider,
        model,
        embedding_text_hash,
        None,
    )
    .await?;

    Ok(())
}

pub fn repository_embedding_text_hash(source_text: &str) -> String {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    hasher.update(source_text.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn repository_vector_doc_id(account_id: i64, repository_id: i64) -> String {
    format!(
        "account:{account_id}:repository:{repository_id}:{}",
        VectorDocumentKind::RepoAnalysisSummary.as_str()
    )
}

pub fn repository_vector_doc_id_for_model(
    account_id: i64,
    repository_id: i64,
    provider: &str,
    model: &str,
) -> String {
    if provider == "legacy" && model == "legacy" {
        return repository_vector_doc_id(account_id, repository_id);
    }

    format!(
        "{}:{}:{}",
        safe_vector_doc_part(provider),
        safe_vector_doc_part(model),
        repository_vector_doc_id(account_id, repository_id)
    )
}

pub fn repository_scope_from_vector_doc_id(vector_doc_id: &str) -> Option<(Option<i64>, i64)> {
    let parts = vector_doc_id.split(':').collect::<Vec<_>>();
    match parts.as_slice() {
        ["account", account_id, "repository", repository_id, kind]
            if *kind == VectorDocumentKind::RepoAnalysisSummary.as_str() =>
        {
            Some((Some(account_id.parse().ok()?), repository_id.parse().ok()?))
        }
        ["repository", repository_id, kind]
            if *kind == VectorDocumentKind::RepoAnalysisSummary.as_str() =>
        {
            Some((None, repository_id.parse().ok()?))
        }
        [_, _, "account", account_id, "repository", repository_id, kind]
            if *kind == VectorDocumentKind::RepoAnalysisSummary.as_str() =>
        {
            Some((Some(account_id.parse().ok()?), repository_id.parse().ok()?))
        }
        [_, _, "repository", repository_id, kind]
            if *kind == VectorDocumentKind::RepoAnalysisSummary.as_str() =>
        {
            Some((None, repository_id.parse().ok()?))
        }
        _ => None,
    }
}

pub fn repository_id_from_vector_doc_id(vector_doc_id: &str) -> Option<i64> {
    repository_scope_from_vector_doc_id(vector_doc_id).map(|(_, repository_id)| repository_id)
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
    provider: &str,
    model: &str,
) -> AppResult<bool> {
    let existing = db
        .vector_documents_for_entity_and_model("repository", repository_id, provider, model)
        .await?;
    Ok(existing.iter().any(|document| {
        document.document_kind == VectorDocumentKind::RepoAnalysisSummary
            && document.vector_doc_id == vector_doc_id
            && document.source_text == source_text
    }))
}

async fn mark_repo_embedding_embedded(
    db: &Db,
    repository_id: i64,
    provider: &str,
    model: &str,
    embedding_text_hash: String,
    embedding_dim: Option<i64>,
) -> AppResult<()> {
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: repository_id,
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
        embedding_dim,
        embedding_text_hash,
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
}

fn safe_vector_doc_part(value: &str) -> String {
    let mut sanitized = String::new();
    for ch in value.trim().chars() {
        if matches!(ch, '/' | '\\') {
            sanitized.push_str("__");
        } else {
            sanitized.push(
                if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                    ch
                } else {
                    '_'
                },
            );
        }
    }

    sanitized.trim_matches('_').to_string()
}
