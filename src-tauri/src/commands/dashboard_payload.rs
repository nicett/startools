use crate::{
    app_state::AppState,
    error::{AppError, AppResult},
    storage::{repositories::AccountRow, Db},
};

use super::{state_access::mounted_account, DashboardPayload};

pub async fn load_dashboard_payload(db: &Db) -> AppResult<DashboardPayload> {
    let current_account = db.current_account().await?;
    load_dashboard_payload_from_account_db(Some(db), current_account).await
}

pub(super) async fn load_dashboard_payload_for_state(
    state: &AppState,
) -> AppResult<DashboardPayload> {
    let current_account = state.controller_db.current_account().await?;
    let Some(account_db) = mounted_account(state).map(|account| account.db.clone()) else {
        return load_dashboard_payload_from_account_db(None, current_account).await;
    };

    load_dashboard_payload_from_account_db(Some(&account_db), current_account).await
}

pub(super) async fn load_dashboard_payload_from_account_db(
    account_db: Option<&Db>,
    current_account: Option<AccountRow>,
) -> AppResult<DashboardPayload> {
    let Some(db) = account_db else {
        let (github_login, last_synced_at_ts) = current_account
            .map(|account| (Some(account.github_login), account.last_synced_at_ts))
            .unwrap_or((None, None));
        return Ok(DashboardPayload {
            collections_count: 0,
            repositories_count: 0,
            failed_tasks_count: 0,
            running_repositories_count: 0,
            pending_repositories_count: 0,
            failed_repositories_count: 0,
            recent_completed_tasks_count: 0,
            total_tokens: 0,
            estimated_cost_usd: 0.0,
            github_login,
            last_synced_at_ts,
        });
    };

    let usage = db.usage_totals().await?;
    let collections_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM collections")
        .fetch_one(db.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count collections: {err}")))?;
    let account_id = current_account.as_ref().map(|account| account.id);
    let progress_counts = db.dashboard_job_progress_counts(account_id).await?;
    let (github_login, repositories_count, last_synced_at_ts) = match current_account {
        Some(account) => {
            let repositories_count = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM repositories WHERE account_id = ?1 AND is_starred = 1",
            )
            .bind(account.id)
            .fetch_one(db.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!(
                    "count starred repositories for account {}: {err}",
                    account.id
                ))
            })?;

            (
                Some(account.github_login),
                repositories_count,
                account.last_synced_at_ts,
            )
        }
        None => (None, 0, None),
    };

    Ok(DashboardPayload {
        collections_count,
        repositories_count,
        failed_tasks_count: progress_counts.failed_repositories_count,
        running_repositories_count: progress_counts.running_repositories_count,
        pending_repositories_count: progress_counts.pending_repositories_count,
        failed_repositories_count: progress_counts.failed_repositories_count,
        recent_completed_tasks_count: progress_counts.recent_completed_tasks_count,
        total_tokens: usage.total_tokens,
        estimated_cost_usd: usage.estimated_cost_usd,
        github_login,
        last_synced_at_ts,
    })
}
