use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("storage error: {0}")]
    Storage(String),
    #[error("github error: {0}")]
    GitHub(String),
    #[error("ai error: {0}")]
    Ai(String),
    #[error("search error: {0}")]
    Search(String),
    #[error("configuration error: {0}")]
    Config(String),
}

#[derive(Debug, Serialize)]
pub struct CommandError {
    pub kind: String,
    pub message: String,
}

impl From<AppError> for CommandError {
    fn from(value: AppError) -> Self {
        let kind = match &value {
            AppError::Storage(_) => "storage",
            AppError::GitHub(_) => "github",
            AppError::Ai(_) => "ai",
            AppError::Search(_) => "search",
            AppError::Config(_) => "config",
        };

        Self {
            kind: kind.to_string(),
            message: value.to_string(),
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
