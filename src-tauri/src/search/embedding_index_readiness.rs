use crate::{
    error::{AppError, AppResult},
    storage::{
        search::{EmbeddingIndexJobStatus, VectorIndexStateInput, VectorIndexStatus},
        Db,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbeddingIndexReadiness {
    pub job_completed: bool,
    pub has_pending_or_running_items: bool,
    pub embedded_count: i64,
    pub ready_to_index_count: i64,
    pub starred_total: i64,
    pub vector_index_status: Option<VectorIndexStatus>,
}

impl EmbeddingIndexReadiness {
    pub fn is_search_available(self) -> bool {
        self.embedded_count > 0 || self.is_strictly_ready()
    }

    pub fn is_strictly_ready(self) -> bool {
        self.job_completed
            && !self.has_pending_or_running_items
            && self.ready_to_index_count == 0
            && match self.vector_index_status {
                Some(VectorIndexStatus::Ready) => true,
                Some(_) => false,
                None => self.starred_total == 0,
            }
    }
}

pub fn active_index_unavailable_reason(
    readiness: Option<EmbeddingIndexReadiness>,
    fallback_status: Option<&str>,
) -> &'static str {
    if let Some(readiness) = readiness {
        if !readiness.job_completed {
            return if let Some(status) = fallback_status {
                active_index_unavailable_fallback_reason(status)
            } else if readiness.has_pending_or_running_items || readiness.ready_to_index_count > 0 {
                "active_index_building"
            } else {
                "active_index_missing"
            };
        }
        return match readiness.vector_index_status {
            Some(VectorIndexStatus::Ready)
                if fallback_status.is_some()
                    && (readiness.has_pending_or_running_items
                        || readiness.ready_to_index_count > 0) =>
            {
                "active_index_building"
            }
            Some(VectorIndexStatus::Ready) => "active_index_unavailable",
            Some(VectorIndexStatus::Rebuilding) => "active_index_building",
            Some(VectorIndexStatus::Failed) => "active_index_failed",
            Some(VectorIndexStatus::Missing) | None => {
                if readiness.has_pending_or_running_items || readiness.ready_to_index_count > 0 {
                    "active_index_building"
                } else {
                    "active_index_missing"
                }
            }
        };
    }

    fallback_status
        .map(active_index_unavailable_fallback_reason)
        .unwrap_or("active_index_missing")
}

fn active_index_unavailable_fallback_reason(status: &str) -> &'static str {
    match status {
        "missing" => "active_index_missing",
        "failed" => "active_index_failed",
        "pending" | "running" | "rebuilding" => "active_index_building",
        _ => "active_index_unavailable",
    }
}

pub async fn embedding_index_readiness(
    account_db: &Db,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<EmbeddingIndexReadiness> {
    let unified_state =
        unified_embedding_index_job_state(account_db, embedding_provider, embedding_model).await?;
    let job_completed = match unified_state.as_ref() {
        Some(state) => state.status == "succeeded",
        None => account_db
            .embedding_index_job_for_model(embedding_provider, embedding_model)
            .await?
            .is_some_and(|job| job.status == EmbeddingIndexJobStatus::Completed),
    };
    let has_pending_or_running_items = match unified_state.as_ref() {
        Some(state) => {
            matches!(state.status.as_str(), "pending" | "running" | "waiting")
                || state.pending_count > 0
                || state.running_count > 0
        }
        None => {
            account_db
                .has_pending_or_running_embedding_job_items(embedding_provider, embedding_model)
                .await?
        }
    };
    let counts = account_db
        .embedding_dependency_counts(embedding_provider, embedding_model)
        .await?;
    let mut vector_index_status = account_db
        .vector_index_state(embedding_provider, embedding_model)
        .await?
        .map(|state| state.status);

    if job_completed
        && !has_pending_or_running_items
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
        has_pending_or_running_items,
        embedded_count: counts.embedded_count,
        ready_to_index_count: counts.ready_to_index_count,
        starred_total: counts.starred_total,
        vector_index_status,
    })
}

struct UnifiedEmbeddingIndexJobState {
    status: String,
    pending_count: i64,
    running_count: i64,
}

async fn unified_embedding_index_job_state(
    account_db: &Db,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<Option<UnifiedEmbeddingIndexJobState>> {
    let row = sqlx::query_as::<_, (String, String)>(
        r#"SELECT id, status
        FROM jobs
        WHERE kind = 'embedding_index'
          AND json_valid(payload_json)
          AND json_extract(payload_json, '$.embedding_provider') = ?1
          AND json_extract(payload_json, '$.embedding_model') = ?2
        ORDER BY updated_at_ts DESC
        LIMIT 1"#,
    )
    .bind(embedding_provider)
    .bind(embedding_model)
    .fetch_optional(account_db.pool())
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "load unified embedding index job for {embedding_provider}:{embedding_model}: {err}"
        ))
    })?;

    let Some((job_id, status)) = row else {
        return Ok(None);
    };
    let counts = account_db.job_item_counts(&job_id).await?;
    Ok(Some(UnifiedEmbeddingIndexJobState {
        status,
        pending_count: counts.pending_count,
        running_count: counts.running_count,
    }))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn readiness(
        job_completed: bool,
        has_pending_or_running_items: bool,
        ready_to_index_count: i64,
        vector_index_status: Option<VectorIndexStatus>,
    ) -> EmbeddingIndexReadiness {
        EmbeddingIndexReadiness {
            job_completed,
            has_pending_or_running_items,
            embedded_count: 0,
            ready_to_index_count,
            starred_total: 0,
            vector_index_status,
        }
    }

    #[test]
    fn active_index_reason_defaults_missing_without_readiness_or_fallback() {
        assert_eq!(
            active_index_unavailable_reason(None, None),
            "active_index_missing"
        );
    }

    #[test]
    fn active_index_reason_uses_fallback_status_when_readiness_is_missing() {
        assert_eq!(
            active_index_unavailable_reason(None, Some("failed")),
            "active_index_failed"
        );
        assert_eq!(
            active_index_unavailable_reason(None, Some("running")),
            "active_index_building"
        );
    }

    #[test]
    fn active_index_reason_preserves_activity_missing_behavior_without_fallback() {
        assert_eq!(
            active_index_unavailable_reason(
                Some(readiness(false, false, 0, Some(VectorIndexStatus::Missing))),
                None,
            ),
            "active_index_missing"
        );
    }

    #[test]
    fn active_index_reason_preserves_command_fallback_for_incomplete_jobs() {
        assert_eq!(
            active_index_unavailable_reason(
                Some(readiness(false, false, 0, Some(VectorIndexStatus::Missing))),
                Some("running"),
            ),
            "active_index_building"
        );
    }

    #[test]
    fn active_index_reason_preserves_ready_with_pending_call_site_difference() {
        let ready_with_pending = Some(readiness(true, true, 0, Some(VectorIndexStatus::Ready)));

        assert_eq!(
            active_index_unavailable_reason(ready_with_pending, None),
            "active_index_unavailable"
        );
        assert_eq!(
            active_index_unavailable_reason(ready_with_pending, Some("ready")),
            "active_index_building"
        );
    }
}
