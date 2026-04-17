use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct RigChatConfig {
    pub provider: String,
    pub base_url: Option<String>,
    pub api_key: String,
    pub model: String,
}

impl RigChatConfig {
    pub fn validate(&self) -> AppResult<()> {
        if self.provider.trim().is_empty() {
            return Err(AppError::Config("chat provider is required".to_string()));
        }
        if self.api_key.trim().is_empty() {
            return Err(AppError::Config("chat api key is required".to_string()));
        }
        if self.model.trim().is_empty() {
            return Err(AppError::Config("chat model is required".to_string()));
        }
        Ok(())
    }
}
