use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{QueryBuilder, Sqlite};

use crate::error::{AppError, AppResult};

use super::Db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncTriggerSource {
    Startup,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncRunStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncRunStage {
    Preparing,
    FetchingUser,
    FetchingStars,
    Reconciling,
    QueueingAnalysis,
    Completed,
    Failed,
}

#[derive(Debug, Clone)]
pub struct NewSyncRun {
    pub account_id: i64,
    pub trigger_source: SyncTriggerSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncChangeKind {
    StarredAdded,
    StarredRemoved,
    MetadataUpdated,
}

#[derive(Debug, Clone)]
pub struct NewSyncRunChange {
    pub sync_run_id: i64,
    pub repository_id: Option<i64>,
    pub github_id: i64,
    pub repository_full_name: String,
    pub change_kind: SyncChangeKind,
    pub change_summary: String,
    pub before_json: Option<Value>,
    pub after_json: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCenterSnapshot {
    pub current: Option<SyncRunPayload>,
    pub latest: Option<SyncRunPayload>,
    pub history: Vec<SyncRunPayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRunPayload {
    pub id: i64,
    pub trigger_source: String,
    pub status: String,
    pub stage: String,
    pub pages_fetched: i64,
    pub starred_seen: i64,
    pub repositories_upserted: i64,
    pub repositories_unstarred: i64,
    pub repositories_metadata_updated: i64,
    pub analysis_tasks_enqueued: i64,
    pub starred_added: i64,
    pub error_message: Option<String>,
    pub started_at_ts: i64,
    pub finished_at_ts: Option<i64>,
    pub changes: Vec<SyncRunChangePayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRunChangePayload {
    pub repository_id: Option<i64>,
    pub github_id: i64,
    pub repository_full_name: String,
    pub change_kind: String,
    pub change_summary: String,
}

#[derive(Debug, Clone)]
struct SyncRunRow {
    id: i64,
    trigger_source: SyncTriggerSource,
    status: SyncRunStatus,
    stage: SyncRunStage,
    pages_fetched: i64,
    starred_seen: i64,
    repositories_upserted: i64,
    repositories_unstarred: i64,
    repositories_metadata_updated: i64,
    analysis_tasks_enqueued: i64,
    error_message: Option<String>,
    started_at_ts: i64,
    finished_at_ts: Option<i64>,
}

pub fn sync_trigger_source_to_db_value(value: SyncTriggerSource) -> &'static str {
    match value {
        SyncTriggerSource::Startup => "startup",
        SyncTriggerSource::Manual => "manual",
    }
}

fn sync_trigger_source_from_db_value(value: &str) -> AppResult<SyncTriggerSource> {
    match value {
        "startup" => Ok(SyncTriggerSource::Startup),
        "manual" => Ok(SyncTriggerSource::Manual),
        other => Err(AppError::Storage(format!(
            "unknown sync trigger source: {other}"
        ))),
    }
}

pub fn sync_run_status_to_db_value(value: SyncRunStatus) -> &'static str {
    match value {
        SyncRunStatus::Pending => "pending",
        SyncRunStatus::Running => "running",
        SyncRunStatus::Succeeded => "succeeded",
        SyncRunStatus::Failed => "failed",
        SyncRunStatus::Interrupted => "interrupted",
    }
}

pub fn sync_stage_to_db_value(value: SyncRunStage) -> &'static str {
    match value {
        SyncRunStage::Preparing => "preparing",
        SyncRunStage::FetchingUser => "fetching_user",
        SyncRunStage::FetchingStars => "fetching_stars",
        SyncRunStage::Reconciling => "reconciling",
        SyncRunStage::QueueingAnalysis => "queueing_analysis",
        SyncRunStage::Completed => "completed",
        SyncRunStage::Failed => "failed",
    }
}

pub fn sync_change_kind_to_db_value(value: SyncChangeKind) -> &'static str {
    match value {
        SyncChangeKind::StarredAdded => "starred_added",
        SyncChangeKind::StarredRemoved => "starred_removed",
        SyncChangeKind::MetadataUpdated => "metadata_updated",
    }
}

fn sync_run_status_from_db_value(value: &str) -> AppResult<SyncRunStatus> {
    match value {
        "pending" => Ok(SyncRunStatus::Pending),
        "running" => Ok(SyncRunStatus::Running),
        "succeeded" => Ok(SyncRunStatus::Succeeded),
        "failed" => Ok(SyncRunStatus::Failed),
        "interrupted" => Ok(SyncRunStatus::Interrupted),
        other => Err(AppError::Storage(format!(
            "unknown sync run status: {other}"
        ))),
    }
}

fn sync_run_stage_from_db_value(value: &str) -> AppResult<SyncRunStage> {
    match value {
        "preparing" => Ok(SyncRunStage::Preparing),
        "fetching_user" => Ok(SyncRunStage::FetchingUser),
        "fetching_stars" => Ok(SyncRunStage::FetchingStars),
        "reconciling" => Ok(SyncRunStage::Reconciling),
        "queueing_analysis" => Ok(SyncRunStage::QueueingAnalysis),
        "completed" => Ok(SyncRunStage::Completed),
        "failed" => Ok(SyncRunStage::Failed),
        other => Err(AppError::Storage(format!(
            "unknown sync run stage: {other}"
        ))),
    }
}

fn transition_error(action: &str, id: i64) -> AppError {
    AppError::Storage(format!(
        "cannot {action} sync run {id}: expected status = 'running' and row to exist"
    ))
}

impl Db {
    pub async fn has_running_sync(&self, account_id: i64) -> AppResult<bool> {
        let count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM sync_runs WHERE account_id = ?1 AND status = 'running'",
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count running sync runs: {err}")))?;

        Ok(count > 0)
    }

    pub async fn create_sync_run(&self, input: NewSyncRun) -> AppResult<i64> {
        let result = sqlx::query(
            r#"INSERT INTO sync_runs (
                account_id, trigger_source, status, stage, started_at_ts, updated_at_ts
            ) VALUES (?1, ?2, 'running', 'preparing', unixepoch(), unixepoch())"#,
        )
        .bind(input.account_id)
        .bind(sync_trigger_source_to_db_value(input.trigger_source))
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("create sync run: {err}")))?;
        Ok(result.last_insert_rowid())
    }

    pub async fn update_sync_run_progress(
        &self,
        run_id: i64,
        stage: SyncRunStage,
        pages_fetched: i64,
        starred_seen: i64,
        repositories_upserted: i64,
        repositories_unstarred: i64,
        repositories_metadata_updated: i64,
        analysis_tasks_enqueued: i64,
    ) -> AppResult<()> {
        let result = sqlx::query(
            r#"UPDATE sync_runs
            SET stage = ?2,
                pages_fetched = ?3,
                starred_seen = ?4,
                repositories_upserted = ?5,
                repositories_unstarred = ?6,
                repositories_metadata_updated = ?7,
                analysis_tasks_enqueued = ?8,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE id = ?1 AND status = 'running'"#,
        )
        .bind(run_id)
        .bind(sync_stage_to_db_value(stage))
        .bind(pages_fetched)
        .bind(starred_seen)
        .bind(repositories_upserted)
        .bind(repositories_unstarred)
        .bind(repositories_metadata_updated)
        .bind(analysis_tasks_enqueued)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("update sync run {run_id}: {err}")))?;
        if result.rows_affected() == 0 {
            return Err(transition_error("update", run_id));
        }
        Ok(())
    }

    pub async fn insert_sync_run_change(&self, input: NewSyncRunChange) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO sync_run_changes (
                sync_run_id, repository_id, github_id, repository_full_name,
                change_kind, change_summary, before_json, after_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
        )
        .bind(input.sync_run_id)
        .bind(input.repository_id)
        .bind(input.github_id)
        .bind(input.repository_full_name)
        .bind(sync_change_kind_to_db_value(input.change_kind))
        .bind(input.change_summary)
        .bind(input.before_json.map(|value| value.to_string()))
        .bind(input.after_json.map(|value| value.to_string()))
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("insert sync change: {err}")))?;
        Ok(())
    }

    pub async fn finish_sync_run_success(
        &self,
        run_id: i64,
        pages_fetched: i64,
        starred_seen: i64,
        repositories_upserted: i64,
        repositories_unstarred: i64,
        repositories_metadata_updated: i64,
        analysis_tasks_enqueued: i64,
    ) -> AppResult<()> {
        let starred_added = self
            .count_sync_changes(run_id, SyncChangeKind::StarredAdded)
            .await?;
        let summary = json!({
            "pages_fetched": pages_fetched,
            "starred_seen": starred_seen,
            "repositories_upserted": repositories_upserted,
            "repositories_unstarred": repositories_unstarred,
            "repositories_metadata_updated": repositories_metadata_updated,
            "analysis_tasks_enqueued": analysis_tasks_enqueued,
            "starred_added": starred_added
        });
        let result = sqlx::query(
            r#"UPDATE sync_runs
            SET status = 'succeeded',
                stage = 'completed',
                pages_fetched = ?2,
                starred_seen = ?3,
                repositories_upserted = ?4,
                repositories_unstarred = ?5,
                repositories_metadata_updated = ?6,
                analysis_tasks_enqueued = ?7,
                summary_json = ?8,
                finished_at = CURRENT_TIMESTAMP,
                finished_at_ts = unixepoch(),
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE id = ?1 AND status = 'running'"#,
        )
        .bind(run_id)
        .bind(pages_fetched)
        .bind(starred_seen)
        .bind(repositories_upserted)
        .bind(repositories_unstarred)
        .bind(repositories_metadata_updated)
        .bind(analysis_tasks_enqueued)
        .bind(summary.to_string())
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("finish sync run {run_id}: {err}")))?;
        if result.rows_affected() == 0 {
            return Err(transition_error("finish", run_id));
        }
        Ok(())
    }

    pub async fn finish_sync_run_failed(&self, run_id: i64, error: &str) -> AppResult<()> {
        let result = sqlx::query(
            r#"UPDATE sync_runs
            SET status = 'failed',
                stage = 'failed',
                error_message = ?2,
                finished_at = CURRENT_TIMESTAMP,
                finished_at_ts = unixepoch(),
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE id = ?1 AND status = 'running'"#,
        )
        .bind(run_id)
        .bind(error)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("fail sync run {run_id}: {err}")))?;
        if result.rows_affected() == 0 {
            return Err(transition_error("fail", run_id));
        }
        Ok(())
    }

    /// Marks every still-running sync run as interrupted and returns how many rows changed.
    pub async fn recover_interrupted_sync_runs(&self) -> AppResult<u64> {
        let result = sqlx::query(
            r#"UPDATE sync_runs
            SET status = 'interrupted',
                stage = 'failed',
                error_message = 'Application stopped before sync completed',
                finished_at = CURRENT_TIMESTAMP,
                finished_at_ts = unixepoch(),
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE status = 'running'"#,
        )
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("recover interrupted sync runs: {err}")))?;
        Ok(result.rows_affected())
    }

    async fn count_sync_changes(&self, run_id: i64, kind: SyncChangeKind) -> AppResult<i64> {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM sync_run_changes WHERE sync_run_id = ?1 AND change_kind = ?2",
        )
        .bind(run_id)
        .bind(sync_change_kind_to_db_value(kind))
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count sync changes: {err}")))
    }

    pub async fn prune_sync_runs(&self, keep: i64) -> AppResult<()> {
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|err| AppError::Storage(format!("begin prune sync runs: {err}")))?;

        sqlx::query(
            r#"DELETE FROM sync_run_changes
            WHERE sync_run_id IN (
                SELECT id
                FROM (
                    SELECT
                        id,
                        ROW_NUMBER() OVER (
                            PARTITION BY account_id
                            ORDER BY id DESC
                        ) AS row_num
                    FROM sync_runs
                    WHERE status != 'running'
                      AND account_id IS NOT NULL
                ) ranked_runs
                WHERE row_num > ?1
            )"#,
        )
        .bind(keep)
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("prune sync changes: {err}")))?;

        sqlx::query(
            r#"DELETE FROM sync_runs
            WHERE id IN (
                SELECT id
                FROM (
                    SELECT
                        id,
                        ROW_NUMBER() OVER (
                            PARTITION BY account_id
                            ORDER BY id DESC
                        ) AS row_num
                    FROM sync_runs
                    WHERE status != 'running'
                      AND account_id IS NOT NULL
                ) ranked_runs
                WHERE row_num > ?1
            )"#,
        )
        .bind(keep)
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("prune sync runs: {err}")))?;

        tx.commit()
            .await
            .map_err(|err| AppError::Storage(format!("commit prune sync runs: {err}")))?;
        Ok(())
    }

    pub async fn sync_center_snapshot(&self) -> AppResult<SyncCenterSnapshot> {
        let runs = load_sync_run_rows(self, 100).await?;
        snapshot_from_runs(self, runs).await
    }

    pub async fn sync_center_snapshot_for_account(
        &self,
        account_id: i64,
    ) -> AppResult<SyncCenterSnapshot> {
        let runs = load_sync_run_rows_for_account(self, account_id, 100).await?;
        snapshot_from_runs(self, runs).await
    }
}

async fn snapshot_from_runs(db: &Db, runs: Vec<SyncRunRow>) -> AppResult<SyncCenterSnapshot> {
    if runs.is_empty() {
        return Ok(SyncCenterSnapshot {
            current: None,
            latest: None,
            history: Vec::new(),
        });
    }

    let current_id = runs
        .iter()
        .find(|run| run.status == SyncRunStatus::Running)
        .map(|run| run.id);
    let latest_id = runs
        .iter()
        .find(|run| run.status != SyncRunStatus::Running)
        .map(|run| run.id);
    let run_ids: Vec<i64> = runs.iter().map(|run| run.id).collect();
    let starred_added_counts = load_starred_added_counts(db, &run_ids).await?;
    let changes_by_run_id = load_sync_changes_for_runs(db, &run_ids).await?;

    let history = runs
        .into_iter()
        .map(|row| SyncRunPayload {
            id: row.id,
            trigger_source: sync_trigger_source_to_db_value(row.trigger_source).to_string(),
            status: sync_run_status_to_db_value(row.status).to_string(),
            stage: sync_stage_to_db_value(row.stage).to_string(),
            pages_fetched: row.pages_fetched,
            starred_seen: row.starred_seen,
            repositories_upserted: row.repositories_upserted,
            repositories_unstarred: row.repositories_unstarred,
            repositories_metadata_updated: row.repositories_metadata_updated,
            analysis_tasks_enqueued: row.analysis_tasks_enqueued,
            starred_added: starred_added_counts.get(&row.id).copied().unwrap_or(0),
            error_message: row.error_message,
            started_at_ts: row.started_at_ts,
            finished_at_ts: row.finished_at_ts,
            changes: changes_by_run_id.get(&row.id).cloned().unwrap_or_default(),
        })
        .collect::<Vec<_>>();

    let current = current_id.and_then(|id| history.iter().find(|run| run.id == id).cloned());
    let latest = latest_id.and_then(|id| history.iter().find(|run| run.id == id).cloned());

    Ok(SyncCenterSnapshot {
        current,
        latest,
        history,
    })
}

async fn load_sync_run_rows(db: &Db, limit: i64) -> AppResult<Vec<SyncRunRow>> {
    load_sync_run_rows_with_clause(db, None, limit).await
}

async fn load_sync_run_rows_for_account(
    db: &Db,
    account_id: i64,
    limit: i64,
) -> AppResult<Vec<SyncRunRow>> {
    load_sync_run_rows_with_clause(db, Some(account_id), limit).await
}

async fn load_sync_run_rows_with_clause(
    db: &Db,
    account_id: Option<i64>,
    limit: i64,
) -> AppResult<Vec<SyncRunRow>> {
    let query = if account_id.is_some() {
        r#"SELECT id, trigger_source, status, stage, pages_fetched, starred_seen,
            repositories_upserted, repositories_unstarred, repositories_metadata_updated,
            analysis_tasks_enqueued, error_message,
            COALESCE(started_at_ts, unixepoch(started_at)),
            COALESCE(finished_at_ts, unixepoch(finished_at))
        FROM sync_runs
        WHERE account_id = ?1
        ORDER BY id DESC
        LIMIT ?2"#
    } else {
        r#"SELECT id, trigger_source, status, stage, pages_fetched, starred_seen,
            repositories_upserted, repositories_unstarred, repositories_metadata_updated,
            analysis_tasks_enqueued, error_message,
            COALESCE(started_at_ts, unixepoch(started_at)),
            COALESCE(finished_at_ts, unixepoch(finished_at))
        FROM sync_runs
        ORDER BY id DESC
        LIMIT ?1"#
    };

    let query = sqlx::query_as::<
        _,
        (
            i64,
            String,
            String,
            String,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            Option<String>,
            i64,
            Option<i64>,
        ),
    >(query);

    let rows = if let Some(account_id) = account_id {
        query
            .bind(account_id)
            .bind(limit)
            .fetch_all(db.pool())
            .await
    } else {
        query.bind(limit).fetch_all(db.pool()).await
    }
    .map_err(|err| AppError::Storage(format!("load sync runs: {err}")))?;

    map_sync_run_rows(rows)
}

fn map_sync_run_rows(
    rows: Vec<(
        i64,
        String,
        String,
        String,
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
        Option<String>,
        i64,
        Option<i64>,
    )>,
) -> AppResult<Vec<SyncRunRow>> {
    rows.into_iter()
        .map(
            |(
                id,
                trigger_source,
                status,
                stage,
                pages_fetched,
                starred_seen,
                repositories_upserted,
                repositories_unstarred,
                repositories_metadata_updated,
                analysis_tasks_enqueued,
                error_message,
                started_at_ts,
                finished_at_ts,
            )| {
                Ok(SyncRunRow {
                    id,
                    trigger_source: sync_trigger_source_from_db_value(&trigger_source)?,
                    status: sync_run_status_from_db_value(&status)?,
                    stage: sync_run_stage_from_db_value(&stage)?,
                    pages_fetched,
                    starred_seen,
                    repositories_upserted,
                    repositories_unstarred,
                    repositories_metadata_updated,
                    analysis_tasks_enqueued,
                    error_message,
                    started_at_ts,
                    finished_at_ts,
                })
            },
        )
        .collect()
}

async fn load_starred_added_counts(db: &Db, run_ids: &[i64]) -> AppResult<HashMap<i64, i64>> {
    if run_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let mut query = QueryBuilder::<Sqlite>::new(
        "SELECT sync_run_id, COUNT(*) FROM sync_run_changes WHERE change_kind = ",
    );
    query.push_bind(sync_change_kind_to_db_value(SyncChangeKind::StarredAdded));
    query.push(" AND sync_run_id IN (");
    {
        let mut separated = query.separated(", ");
        for run_id in run_ids {
            separated.push_bind(run_id);
        }
    }
    query.push(") GROUP BY sync_run_id");

    let rows: Vec<(i64, i64)> = query
        .build_query_as()
        .fetch_all(db.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load sync change counts: {err}")))?;

    Ok(rows.into_iter().collect())
}

async fn load_sync_changes_for_runs(
    db: &Db,
    run_ids: &[i64],
) -> AppResult<HashMap<i64, Vec<SyncRunChangePayload>>> {
    if run_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let mut query = QueryBuilder::<Sqlite>::new(
        "SELECT sync_run_id, repository_id, github_id, repository_full_name, change_kind, change_summary FROM sync_run_changes WHERE sync_run_id IN (",
    );
    {
        let mut separated = query.separated(", ");
        for run_id in run_ids {
            separated.push_bind(run_id);
        }
    }
    query.push(") ORDER BY sync_run_id DESC, id ASC");

    let rows: Vec<(i64, Option<i64>, i64, String, String, String)> = query
        .build_query_as()
        .fetch_all(db.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load sync changes: {err}")))?;

    let mut changes_by_run_id: HashMap<i64, Vec<SyncRunChangePayload>> = HashMap::new();
    for (
        sync_run_id,
        repository_id,
        github_id,
        repository_full_name,
        change_kind,
        change_summary,
    ) in rows
    {
        changes_by_run_id
            .entry(sync_run_id)
            .or_default()
            .push(SyncRunChangePayload {
                repository_id,
                github_id,
                repository_full_name,
                change_kind,
                change_summary,
            });
    }

    Ok(changes_by_run_id)
}
