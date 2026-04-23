use crate::{github::SyncSupervisor, storage::Db};

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub sqlite_db_path: String,
    pub vector_db_path: String,
    pub sync_supervisor: SyncSupervisor,
}

impl AppState {
    pub fn new(
        db: Db,
        sqlite_db_path: impl Into<String>,
        vector_db_path: impl Into<String>,
    ) -> Self {
        let sync_supervisor = SyncSupervisor::new(db.clone());
        Self {
            db,
            sqlite_db_path: sqlite_db_path.into(),
            vector_db_path: vector_db_path.into(),
            sync_supervisor,
        }
    }
}
