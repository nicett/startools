use crate::{github::SyncSupervisor, storage::Db};

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub vector_db_path: String,
    pub sync_supervisor: SyncSupervisor,
}

impl AppState {
    pub fn new(db: Db, vector_db_path: impl Into<String>) -> Self {
        let sync_supervisor = SyncSupervisor::new(db.clone());
        Self {
            db,
            vector_db_path: vector_db_path.into(),
            sync_supervisor,
        }
    }
}
