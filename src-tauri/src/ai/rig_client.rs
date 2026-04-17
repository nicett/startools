use crate::{
    domain::UsageRecord,
    error::{AppError, AppResult},
    storage::AppSettings,
};

#[derive(Clone)]
pub struct RigChatConfig {
    pub provider: String,
    pub base_url: Option<String>,
    pub api_key: String,
    pub model: String,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

impl std::fmt::Debug for RigChatConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RigChatConfig")
            .field("provider", &self.provider)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .field("input_price_per_million", &self.input_price_per_million)
            .field("output_price_per_million", &self.output_price_per_million)
            .finish()
    }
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
        let provider = self.provider.trim();
        if !matches!(provider, "openai" | "openai-compatible" | "anthropic") {
            return Err(AppError::Config(format!(
                "unsupported chat provider '{provider}'"
            )));
        }
        Ok(())
    }
}

pub fn rig_chat_config_from_settings(settings: &AppSettings) -> AppResult<RigChatConfig> {
    let provider = required_setting(settings.chat_provider.as_deref(), "chat provider")?;
    let api_key = required_setting(settings.chat_api_key.as_deref(), "chat api key")?;
    let model = required_setting(settings.chat_model.as_deref(), "chat model")?;

    let config = RigChatConfig {
        provider: provider.to_string(),
        base_url: settings
            .chat_base_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned),
        api_key: api_key.to_string(),
        model: model.to_string(),
        input_price_per_million: settings.input_price_per_million,
        output_price_per_million: settings.output_price_per_million,
    };
    config.validate()?;
    Ok(config)
}

pub fn map_openai_usage(
    prompt_tokens: usize,
    total_tokens: usize,
    input_price_per_million: Option<f64>,
    output_price_per_million: Option<f64>,
) -> UsageRecord {
    let output_tokens = total_tokens.saturating_sub(prompt_tokens);
    UsageRecord {
        input_tokens: Some(prompt_tokens as i64),
        output_tokens: Some(output_tokens as i64),
        total_tokens: Some(total_tokens as i64),
        input_price_per_million,
        output_price_per_million,
    }
}

pub fn map_anthropic_usage(
    input_tokens: u64,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    output_tokens: u64,
    input_price_per_million: Option<f64>,
    output_price_per_million: Option<f64>,
) -> UsageRecord {
    let normalized_input = input_tokens
        + cache_read_input_tokens.unwrap_or(0)
        + cache_creation_input_tokens.unwrap_or(0);
    let total = normalized_input + output_tokens;
    UsageRecord {
        input_tokens: Some(normalized_input as i64),
        output_tokens: Some(output_tokens as i64),
        total_tokens: Some(total as i64),
        input_price_per_million,
        output_price_per_million,
    }
}

fn required_setting<'a>(value: Option<&'a str>, label: &str) -> AppResult<&'a str> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::Config(format!("{label} is required")))
}
