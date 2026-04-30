pub mod account_bootstrap;
pub mod controller_migrations;
pub mod jobs;
pub mod migrations;
pub mod repositories;
pub mod search;
pub mod settings;
pub mod sync_runs;
pub mod tasks;
pub mod usage;

use std::{path::Path, time::Duration};

use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    SqlitePool,
};

use crate::error::{AppError, AppResult};

pub use jobs::{
    JobCenterFilter, JobInput, JobItemCounts, JobItemInput, JobItemRow, JobItemUpdateInput,
    JobKind, JobRow, JobStage, JobStatus, JobUpdateInput,
};
pub use repositories::RepositoryInput;
pub use settings::{AppSettings, SettingsInput};
pub use sync_runs::{
    NewSyncRun, NewSyncRunChange, SyncCenterSnapshot, SyncChangeKind, SyncRunStage, SyncRunStatus,
    SyncTriggerSource,
};
pub use tasks::{NewTask, StoredTask};
pub use usage::{UsageInput, UsageTotals};

#[derive(Clone)]
pub struct Db {
    pool: SqlitePool,
}

impl Db {
    pub async fn in_memory() -> AppResult<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let db = Self { pool };
        migrations::run(&db.pool).await?;
        Ok(db)
    }

    pub async fn controller_in_memory() -> AppResult<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let db = Self { pool };
        controller_migrations::run(&db.pool).await?;
        Ok(db)
    }

    pub async fn connect(path: impl AsRef<Path>) -> AppResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(30));
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let db = Self { pool };
        migrations::run(&db.pool).await?;
        Ok(db)
    }

    pub async fn connect_controller(path: impl AsRef<Path>) -> AppResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(30));
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let db = Self { pool };
        controller_migrations::run(&db.pool).await?;
        Ok(db)
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }
}
