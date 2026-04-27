use crate::{
    error::AppResult,
    search::repository_indexer::enqueue_repository_vector_index_for_model,
    storage::{
        search::{EmbeddingIndexJobInput, EmbeddingIndexJobStatus},
        Db,
    },
};

pub fn embedding_index_job_id(provider: &str, model: &str) -> String {
    format!(
        "embedding-index-{}-{}",
        sanitized_job_id_part(provider),
        sanitized_job_id_part(model)
    )
}

pub async fn start_or_resume_embedding_index_job(
    db: &Db,
    provider: &str,
    model: &str,
    embedding_dim: Option<i64>,
) -> AppResult<()> {
    let repo_ids = db.repo_ids_requiring_embedding(provider, model).await?;
    let status = if repo_ids.is_empty() {
        EmbeddingIndexJobStatus::Completed
    } else {
        EmbeddingIndexJobStatus::Running
    };
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: embedding_index_job_id(provider, model),
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
        embedding_dim,
        status,
        total_count: repo_ids.len() as i64,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await?;

    for repo_id in repo_ids {
        if db
            .has_pending_repository_vector_index_task_for_model(repo_id, provider, model)
            .await?
        {
            continue;
        }
        enqueue_repository_vector_index_for_model(db, repo_id, provider, model, true).await?;
    }

    Ok(())
}

fn sanitized_job_id_part(value: &str) -> String {
    let mut sanitized = String::new();
    let mut previous_was_separator = false;
    for ch in value.trim().chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch);
            previous_was_separator = false;
        } else if !previous_was_separator {
            sanitized.push('-');
            previous_was_separator = true;
        }
    }

    sanitized.trim_matches('-').to_string()
}
