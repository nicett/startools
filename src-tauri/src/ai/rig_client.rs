use async_trait::async_trait;
use rig::{
    client::completion::CompletionClient,
    completion::{AssistantContent, CompletionModel},
    providers::{anthropic, openai},
    OneOrMany,
};
use serde_json::json;

use crate::{
    domain::UsageRecord,
    error::{AppError, AppResult},
    storage::AppSettings,
};

use super::{
    parse_repo_analysis, prompts::REPO_ANALYSIS_SYSTEM_PROMPT, AiResponse, RepoAnalysisInput,
    RepoAnalysisOutput, RepoAnalyzer,
};

const STARTOOLS_USER_AGENT: &str = concat!("StarTools/", env!("CARGO_PKG_VERSION"));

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

pub fn assistant_text(choice: OneOrMany<AssistantContent>) -> AppResult<String> {
    let text = choice
        .into_iter()
        .filter_map(|content| match content {
            AssistantContent::Text(text) => Some(text.text),
            AssistantContent::ToolCall(_)
            | AssistantContent::Reasoning(_)
            | AssistantContent::Image(_) => None,
        })
        .collect::<Vec<_>>()
        .join("");

    if text.trim().is_empty() {
        return Err(AppError::Ai(
            "chat model response did not contain text".to_string(),
        ));
    }

    Ok(text)
}

#[derive(Clone, Debug)]
pub struct RigRepoAnalyzer {
    config: RigChatConfig,
}

impl RigRepoAnalyzer {
    pub fn new(config: RigChatConfig) -> Self {
        Self { config }
    }

    pub async fn test_chat(&self) -> AppResult<String> {
        match self.config.provider.trim() {
            "openai" | "openai-compatible" => {
                let client = openai_completions_client(&self.config)?;
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request("Return exactly: ok")
                    .preamble("You are a health check endpoint.".to_string())
                    .temperature(0.0)
                    .send()
                    .await
                    .map_err(|err| {
                        AppError::Ai(format!("OpenAI-compatible chat request failed: {err}"))
                    })?;
                assistant_text(response.choice)
            }
            "anthropic" => {
                let client = anthropic_client(&self.config)?;
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request("Return exactly: ok")
                    .preamble("You are a health check endpoint.".to_string())
                    .temperature(0.0)
                    .max_tokens(16)
                    .send()
                    .await
                    .map_err(|err| AppError::Ai(format!("Anthropic chat request failed: {err}")))?;
                assistant_text(response.choice)
            }
            provider => Err(AppError::Config(format!(
                "unsupported chat provider '{provider}'"
            ))),
        }
    }
}

#[async_trait]
impl RepoAnalyzer for RigRepoAnalyzer {
    fn provider(&self) -> &str {
        self.config.provider.trim()
    }

    fn model(&self) -> &str {
        self.config.model.trim()
    }

    async fn analyze_repo(
        &self,
        input: RepoAnalysisInput,
    ) -> AppResult<AiResponse<RepoAnalysisOutput>> {
        let prompt = input.to_prompt();

        match self.config.provider.trim() {
            "openai" | "openai-compatible" => {
                let client = openai_completions_client(&self.config)?;
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request(prompt)
                    .preamble(REPO_ANALYSIS_SYSTEM_PROMPT.to_string())
                    .temperature(0.0)
                    .additional_params(json!({ "response_format": { "type": "json_object" } }))
                    .send()
                    .await
                    .map_err(|err| {
                        AppError::Ai(format!(
                            "OpenAI-compatible repository analysis failed: {err}"
                        ))
                    })?;
                let usage = response.raw_response.usage.as_ref().map(|usage| {
                    map_openai_usage(
                        usage.prompt_tokens,
                        usage.total_tokens,
                        self.config.input_price_per_million,
                        self.config.output_price_per_million,
                    )
                });
                let raw_usage_json = response.raw_response.usage.as_ref().map(|usage| {
                    json!({
                        "prompt_tokens": usage.prompt_tokens,
                        "total_tokens": usage.total_tokens,
                    })
                });
                let text = assistant_text(response.choice)?;
                Ok(AiResponse {
                    output: parse_repo_analysis(&text)?,
                    usage,
                    raw_usage_json,
                })
            }
            "anthropic" => {
                let client = anthropic_client(&self.config)?;
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request(prompt)
                    .preamble(REPO_ANALYSIS_SYSTEM_PROMPT.to_string())
                    .temperature(0.0)
                    .max_tokens(4096)
                    .send()
                    .await
                    .map_err(|err| {
                        AppError::Ai(format!("Anthropic repository analysis failed: {err}"))
                    })?;
                let usage = map_anthropic_usage(
                    response.raw_response.usage.input_tokens,
                    response.raw_response.usage.cache_read_input_tokens,
                    response.raw_response.usage.cache_creation_input_tokens,
                    response.raw_response.usage.output_tokens,
                    self.config.input_price_per_million,
                    self.config.output_price_per_million,
                );
                let raw_usage_json = serde_json::to_value(&response.raw_response.usage).ok();
                let text = assistant_text(response.choice)?;
                Ok(AiResponse {
                    output: parse_repo_analysis(&text)?,
                    usage: Some(usage),
                    raw_usage_json,
                })
            }
            provider => Err(AppError::Config(format!(
                "unsupported chat provider '{provider}'"
            ))),
        }
    }
}

fn required_setting<'a>(value: Option<&'a str>, label: &str) -> AppResult<&'a str> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::Config(format!("{label} is required")))
}

fn openai_client(config: &RigChatConfig) -> AppResult<openai::Client> {
    config.validate()?;

    let mut builder = openai::Client::builder().api_key(config.api_key.trim());
    if let Some(base_url) = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        builder = builder.base_url(base_url);
    }

    builder
        .http_client(rig_http_client()?)
        .build()
        .map_err(|err| AppError::Ai(format!("build OpenAI-compatible client: {err}")))
}

fn openai_completions_client(config: &RigChatConfig) -> AppResult<openai::CompletionsClient> {
    Ok(openai_client(config)?.completions_api())
}

fn anthropic_client(config: &RigChatConfig) -> AppResult<anthropic::Client> {
    config.validate()?;

    let mut builder = anthropic::Client::builder().api_key(config.api_key.trim());
    if let Some(base_url) = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        builder = builder.base_url(base_url);
    }
    builder
        .http_client(rig_http_client()?)
        .build()
        .map_err(|err| AppError::Ai(format!("build Anthropic client: {err}")))
}

fn rig_http_client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(STARTOOLS_USER_AGENT)
        .build()
        .map_err(|err| AppError::Ai(format!("build HTTP client for Rig provider: {err}")))
}
