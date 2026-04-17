use crate::error::AppResult;
use crate::storage::{Db, StoredTask};

pub trait TaskHandler: Send + Sync {
    fn can_handle(&self, task: &StoredTask) -> bool;
}

pub async fn recover_tasks(db: &Db) -> AppResult<u64> {
    db.recover_interrupted_tasks().await
}
