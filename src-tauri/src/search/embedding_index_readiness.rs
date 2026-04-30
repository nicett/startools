use crate::{
    error::AppResult,
    storage::{
        search::{EmbeddingIndexJobStatus, VectorIndexStateInput, VectorIndexStatus},
        Db,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbeddingIndexReadiness {
    pub job_completed: bool,
    pub has_pending_or_running_tasks: bool,
    pub ready_to_index_count: i64,
    pub starred_total: i64,
    pub vector_index_status: Option<VectorIndexStatus>,
}

impl EmbeddingIndexReadiness {
    pub fn is_strictly_ready(self) -> bool {
        self.job_completed
            && !self.has_pending_or_running_tasks
            && self.ready_to_index_count == 0
            && match self.vector_index_status {
                Some(VectorIndexStatus::Ready) => true,
                Some(_) => false,
                None => self.starred_total == 0,
            }
    }
}

pub async fn embedding_index_readiness(
    account_db: &Db,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<EmbeddingIndexReadiness> {
    let job_completed = account_db
        .embedding_index_job_for_model(embedding_provider, embedding_model)
        .await?
        .is_some_and(|job| job.status == EmbeddingIndexJobStatus::Completed);
    let has_pending_or_running_tasks = account_db
        .has_pending_or_running_vector_index_tasks(embedding_provider, embedding_model)
        .await?;
    let counts = account_db
        .embedding_dependency_counts(embedding_provider, embedding_model)
        .await?;
    let mut vector_index_status = account_db
        .vector_index_state(embedding_provider, embedding_model)
        .await?
        .map(|state| state.status);

    if job_completed
        && !has_pending_or_running_tasks
        && counts.starred_total > 0
        && counts.embedded_count == counts.starred_total
        && counts.ready_to_index_count == 0
        && counts.waiting_for_analysis_count == 0
        && counts.failed_count == 0
        && matches!(vector_index_status, None | Some(VectorIndexStatus::Missing))
    {
        account_db
            .upsert_vector_index_state(VectorIndexStateInput {
                embedding_provider: embedding_provider.to_string(),
                embedding_model: embedding_model.to_string(),
                status: VectorIndexStatus::Ready,
                total_repositories: counts.starred_total,
                indexed_repositories: counts.embedded_count,
                last_error: None,
            })
            .await?;
        vector_index_status = Some(VectorIndexStatus::Ready);
    }

    Ok(EmbeddingIndexReadiness {
        job_completed,
        has_pending_or_running_tasks,
        ready_to_index_count: counts.ready_to_index_count,
        starred_total: counts.starred_total,
        vector_index_status,
    })
}

pub async fn promote_active_embedding_model_if_strictly_ready(
    settings_db: &Db,
    account_db: &Db,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<()> {
    let settings = settings_db.get_settings().await?;
    let desired_matches = settings.as_ref().is_some_and(|settings| {
        settings.embedding_provider.as_deref() == Some(embedding_provider)
            && settings.embedding_model.as_deref() == Some(embedding_model)
    });
    if !desired_matches {
        return Ok(());
    }

    if !embedding_index_readiness(account_db, embedding_provider, embedding_model)
        .await?
        .is_strictly_ready()
    {
        return Ok(());
    }

    settings_db
        .set_active_embedding_model(embedding_provider, embedding_model)
        .await?;

    Ok(())
}
