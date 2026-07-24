use std::path::Path;

use tokio::time::Duration;

use crate::error::{AppError, AppResult};

const FILE_RENAME_ATTEMPTS: usize = 20;
const FILE_RENAME_RETRY_DELAY: Duration = Duration::from_millis(50);

fn retry_transient_file_operation(
    max_attempts: usize,
    retry_delay: Duration,
    mut operation: impl FnMut() -> std::io::Result<()>,
) -> std::io::Result<()> {
    let max_attempts = max_attempts.max(1);
    for attempt in 1..=max_attempts {
        match operation() {
            Ok(()) => return Ok(()),
            Err(error)
                if attempt < max_attempts
                    && (error.kind() == std::io::ErrorKind::PermissionDenied
                        || (cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)))) =>
            {
                std::thread::sleep(retry_delay);
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("retry loop returns on its final attempt")
}

pub(super) async fn quarantine_account_storage_root(
    account_root: &Path,
) -> AppResult<std::path::PathBuf> {
    let account_root = account_root.to_path_buf();
    let file_name = account_root
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::Storage("resolve account storage directory name".to_string()))?;
    let quarantine_path =
        account_root.with_file_name(format!(".{file_name}.purging-{}", uuid::Uuid::new_v4()));
    let source = account_root.clone();
    let target = quarantine_path.clone();
    tokio::task::spawn_blocking(move || {
        retry_transient_file_operation(FILE_RENAME_ATTEMPTS, FILE_RENAME_RETRY_DELAY, || {
            std::fs::rename(&source, &target)
        })
    })
    .await
    .map_err(|err| AppError::Storage(format!("join account storage quarantine task: {err}")))?
    .map_err(|err| AppError::Storage(format!("quarantine account storage: {err}")))?;
    Ok(quarantine_path)
}

pub(super) async fn restore_quarantined_account_storage(
    quarantine_path: &Path,
    account_root: &Path,
) -> AppResult<()> {
    let source = quarantine_path.to_path_buf();
    let target = account_root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        retry_transient_file_operation(FILE_RENAME_ATTEMPTS, FILE_RENAME_RETRY_DELAY, || {
            std::fs::rename(&source, &target)
        })
    })
    .await
    .map_err(|err| AppError::Storage(format!("join account storage restore task: {err}")))?
    .map_err(|err| AppError::Storage(format!("restore account storage: {err}")))
}

pub(super) async fn delete_account_storage_root(account_root: &Path) -> AppResult<()> {
    let account_root = account_root.to_path_buf();
    let mut last_error = None;
    for attempt in 0..5 {
        let deletion_path = account_root.clone();
        let delete_result =
            tokio::task::spawn_blocking(move || std::fs::remove_dir_all(deletion_path))
                .await
                .map_err(|err| {
                    AppError::Storage(format!("join account storage deletion task: {err}"))
                })?;
        match delete_result {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) if attempt < 4 => {
                last_error = Some(err);
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(err) => {
                return Err(AppError::Storage(format!("delete account storage: {err}")));
            }
        }
    }

    let err = last_error.expect("retry loop stores the last deletion error");
    Err(AppError::Storage(format!("delete account storage: {err}")))
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, io};

    use super::retry_transient_file_operation;

    #[test]
    fn transient_file_lock_is_retried() {
        let attempts = Cell::new(0);

        retry_transient_file_operation(3, std::time::Duration::ZERO, || {
            attempts.set(attempts.get() + 1);
            if attempts.get() < 3 {
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "locked"))
            } else {
                Ok(())
            }
        })
        .unwrap();

        assert_eq!(attempts.get(), 3);
    }

    #[test]
    fn non_transient_file_error_is_not_retried() {
        let attempts = Cell::new(0);

        let error = retry_transient_file_operation(3, std::time::Duration::ZERO, || {
            attempts.set(attempts.get() + 1);
            Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid"))
        })
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(attempts.get(), 1);
    }
}
