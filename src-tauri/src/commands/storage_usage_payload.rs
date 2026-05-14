use crate::system::storage_usage::StorageUsageSnapshot;

use super::StorageUsagePayload;

impl StorageUsagePayload {
    pub fn empty() -> Self {
        StorageUsageSnapshot {
            sqlite_bytes: 0,
            vector_bytes: 0,
            total_bytes: 0,
            calculated_at: chrono::Utc::now().timestamp(),
        }
        .into()
    }
}

impl From<StorageUsageSnapshot> for StorageUsagePayload {
    fn from(value: StorageUsageSnapshot) -> Self {
        Self {
            sqlite_bytes: value.sqlite_bytes,
            vector_bytes: value.vector_bytes,
            total_bytes: value.total_bytes,
            calculated_at: value.calculated_at,
        }
    }
}
