use crate::error::{AppError, CommandError};

pub(super) const PURGE_SYNC_RUNNING_MESSAGE: &str =
    "Cannot purge account while sync is still running";
pub(super) const PURGE_REPOSITORY_JOBS_RUNNING_MESSAGE: &str =
    "Cannot purge account while repository jobs are still running";

pub(super) fn sanitize_command_error(error: AppError, message: &str) -> CommandError {
    let mut error = CommandError::from(error);
    error.message = message.to_string();
    error
}

pub(super) fn sanitize_purge_command_error(error: AppError) -> CommandError {
    match error {
        AppError::Config(message)
            if message == PURGE_SYNC_RUNNING_MESSAGE
                || message == PURGE_REPOSITORY_JOBS_RUNNING_MESSAGE =>
        {
            CommandError {
                kind: "config".to_string(),
                message,
            }
        }
        other => sanitize_command_error(other, "Failed to purge account and sign out"),
    }
}
