use std::path::Path;

use tokio::time::Duration;

use crate::error::{AppError, AppResult};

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
