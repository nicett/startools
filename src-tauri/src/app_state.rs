use crate::storage::Db;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub vector_db_path: String,
}

impl AppState {
    pub fn new(db: Db, vector_db_path: impl Into<String>) -> Self {
        Self {
            db,
            vector_db_path: vector_db_path.into(),
        }
    }
}
