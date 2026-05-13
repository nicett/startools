use std::path::PathBuf;
use std::{fs, io, path::Path};

use chrono::Utc;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageUsageSnapshot {
    pub sqlite_bytes: u64,
    pub vector_bytes: u64,
    pub total_bytes: u64,
    pub calculated_at: i64,
}

pub fn calculate_storage_usage(
    sqlite_db_path: impl AsRef<Path>,
    vector_db_path: impl AsRef<Path>,
) -> AppResult<StorageUsageSnapshot> {
    let sqlite_bytes = file_size_or_zero(sqlite_db_path.as_ref()).unwrap_or(0);
    let vector_bytes = path_size_or_zero(vector_db_path.as_ref()).unwrap_or(0);

    Ok(StorageUsageSnapshot {
        sqlite_bytes,
        vector_bytes,
        total_bytes: sqlite_bytes.saturating_add(vector_bytes),
        calculated_at: Utc::now().timestamp(),
    })
}

pub async fn calculate_storage_usage_async(
    sqlite_db_path: impl AsRef<Path>,
    vector_db_path: impl AsRef<Path>,
) -> AppResult<StorageUsageSnapshot> {
    let sqlite_db_path: PathBuf = sqlite_db_path.as_ref().to_path_buf();
    let vector_db_path: PathBuf = vector_db_path.as_ref().to_path_buf();

    tokio::task::spawn_blocking(move || calculate_storage_usage(sqlite_db_path, vector_db_path))
        .await
        .map_err(|err| AppError::Config(format!("join storage usage task: {err}")))?
}

fn file_size_or_zero(path: &Path) -> AppResult<u64> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.len()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(AppError::Config(format!(
            "read storage usage for {}: {error}",
            path.display()
        ))),
    }
}

fn path_size_or_zero(path: &Path) -> AppResult<u64> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => directory_size(path),
        Ok(metadata) => Ok(metadata.len()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(AppError::Config(format!(
            "read storage usage for {}: {error}",
            path.display()
        ))),
    }
}

fn directory_size(path: &Path) -> AppResult<u64> {
    let mut total_bytes: u64 = 0;
    let entries = fs::read_dir(path).map_err(|error| {
        AppError::Config(format!(
            "list storage usage directory {}: {error}",
            path.display()
        ))
    })?;

    for entry in entries {
        let entry = entry.map_err(|error| {
            AppError::Config(format!(
                "read storage usage entry in {}: {error}",
                path.display()
            ))
        })?;
        let entry_path = entry.path();
        let metadata = entry.metadata().map_err(|error| {
            AppError::Config(format!(
                "read storage usage metadata for {}: {error}",
                entry_path.display()
            ))
        })?;

        total_bytes = if metadata.is_dir() {
            total_bytes.saturating_add(directory_size(&entry_path)?)
        } else {
            total_bytes.saturating_add(metadata.len())
        };
    }

    Ok(total_bytes)
}
