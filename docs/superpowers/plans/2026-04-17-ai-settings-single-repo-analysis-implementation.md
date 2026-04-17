# AI Settings Single Repository Analysis Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the first real AI loop: save local AI settings, test the configured chat model, analyze one synced GitHub Star through Rig, persist analysis and token usage, and show the result in the bilingual settings panel.

**Architecture:** Keep this as a synchronous command-driven slice, not a background worker. Rust owns provider configuration, Rig calls, JSON parsing, repository selection, persistence, and redaction; React owns local form state, language strings, and button/status behavior. Existing storage tables are sufficient, so this plan expands payloads and commands without adding migrations.

**Tech Stack:** Rust, Tauri 2, `rig-core`, SQLite/sqlx, React 19, Vite, TypeScript, `react-i18next`, Vitest

---

## File Structure

- Modify: `src-tauri/src/commands.rs`
  - Expand `SettingsPayload`.
  - Add `ChatTestPayload`, `AnalyzeRepositoryPayload`, and Tauri command wrappers.
  - Add command helper functions for chat testing and first-star analysis.
- Modify: `src-tauri/src/ai/rig_client.rs`
  - Normalize chat configuration from `AppSettings`.
  - Support OpenAI-compatible and Anthropic provider validation.
  - Add usage mapping helpers and real `RigRepoAnalyzer`.
- Modify: `src-tauri/src/ai/mod.rs`
  - Re-export real analyzer/config helpers needed by commands and tests.
- Modify: `src-tauri/src/analysis/mod.rs`
  - Allow analysis calls to preserve provider/model metadata in `usage_records`.
- Modify: `src-tauri/src/storage/repositories.rs`
  - Add deterministic `first_unanalyzed_starred_repository`.
- Modify: `src-tauri/src/lib.rs`
  - Register new Tauri commands.
- Modify: `src-tauri/tests/ai_parser_tests.rs`
  - Add provider validation and usage mapping tests.
- Modify: `src-tauri/tests/command_contract_tests.rs`
  - Add settings payload serialization and no-work command tests.
- Modify: `src-tauri/tests/storage_tests.rs`
  - Add first unanalyzed starred repository selection tests.
- Modify: `frontend/src/types.ts`
  - Expand settings payload/input types and add chat/analyze response types.
- Modify: `frontend/src/lib/api.ts`
  - Add `testChatModel()` and `analyzeFirstStar()`.
- Modify: `frontend/src/i18n/resources.ts`
  - Add new English and Simplified Chinese strings.
- Modify: `frontend/src/components/SettingsPage.tsx`
  - Render AI configuration form, save/test/analyze buttons, and local statuses.
- Modify: `frontend/src/__tests__/settings-page.test.tsx`
  - Cover AI form rendering and events.
- Modify: `frontend/src/App.tsx`
  - Add state and handlers for saving settings, testing chat, and analyzing first star.
- Modify: `frontend/src/App.test.tsx`
  - Cover new settings wiring at app shell level.

## Task 1: Expand Settings Contract Without Secrets

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`
- Modify: `frontend/src/types.ts`

- [ ] **Step 1: Write failing Rust settings payload serialization test**

Add to `src-tauri/tests/command_contract_tests.rs`:

```rust
#[test]
fn settings_payload_serializes_ai_status_without_secrets() {
    let payload = SettingsPayload {
        github_configured: true,
        chat_provider: Some("openai-compatible".to_string()),
        chat_model: Some("gpt-4o-mini".to_string()),
        chat_configured: true,
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_model: Some("text-embedding-3-small".to_string()),
        embedding_configured: true,
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        input_price_per_million: Some(0.15),
        output_price_per_million: Some(0.60),
        local_credentials_notice: "Credentials are stored locally on this machine.".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    let object = json.as_object().unwrap();

    assert_eq!(json["chat_provider"], "openai-compatible");
    assert_eq!(json["chat_model"], "gpt-4o-mini");
    assert_eq!(json["chat_configured"], true);
    assert_eq!(json["embedding_configured"], true);
    assert_eq!(json["input_price_per_million"], 0.15);
    assert!(object.get("chat_api_key").is_none());
    assert!(object.get("embedding_api_key").is_none());
}
```

- [ ] **Step 2: Run the failing command contract test**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml settings_payload_serializes_ai_status_without_secrets --test command_contract_tests
```

Expected: FAIL because `SettingsPayload` does not yet have the new fields.

- [ ] **Step 3: Expand `SettingsPayload` and empty defaults**

In `src-tauri/src/commands.rs`, replace `SettingsPayload` with:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsPayload {
    pub github_configured: bool,
    pub chat_provider: Option<String>,
    pub chat_model: Option<String>,
    pub chat_configured: bool,
    pub chat_base_url: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub embedding_configured: bool,
    pub embedding_base_url: Option<String>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub local_credentials_notice: String,
}
```

Update `SettingsPayload::empty()`:

```rust
impl SettingsPayload {
    pub fn empty() -> Self {
        Self {
            github_configured: false,
            chat_provider: None,
            chat_model: None,
            chat_configured: false,
            chat_base_url: None,
            embedding_provider: None,
            embedding_model: None,
            embedding_configured: false,
            embedding_base_url: None,
            input_price_per_million: None,
            output_price_per_million: None,
            local_credentials_notice: "Credentials are stored locally on this machine and are not uploaded to an application backend.".to_string(),
        }
    }
}
```

- [ ] **Step 4: Populate non-secret AI status in `load_settings_payload`**

In `src-tauri/src/commands.rs`, update the `Some(settings)` branch:

```rust
Some(settings) => {
    let github_configured = settings
        .github_token
        .as_deref()
        .map(str::trim)
        .is_some_and(|token| !token.is_empty());
    let chat_configured = settings
        .chat_api_key
        .as_deref()
        .map(str::trim)
        .is_some_and(|key| !key.is_empty())
        && settings
            .chat_provider
            .as_deref()
            .map(str::trim)
            .is_some_and(|provider| !provider.is_empty())
        && settings
            .chat_model
            .as_deref()
            .map(str::trim)
            .is_some_and(|model| !model.is_empty());
    let embedding_configured = settings
        .embedding_api_key
        .as_deref()
        .map(str::trim)
        .is_some_and(|key| !key.is_empty())
        && settings
            .embedding_provider
            .as_deref()
            .map(str::trim)
            .is_some_and(|provider| !provider.is_empty())
        && settings
            .embedding_model
            .as_deref()
            .map(str::trim)
            .is_some_and(|model| !model.is_empty());

    SettingsPayload {
        github_configured,
        chat_provider: settings.chat_provider,
        chat_model: settings.chat_model,
        chat_configured,
        chat_base_url: settings.chat_base_url,
        embedding_provider: settings.embedding_provider,
        embedding_model: settings.embedding_model,
        embedding_configured,
        embedding_base_url: settings.embedding_base_url,
        input_price_per_million: settings.input_price_per_million,
        output_price_per_million: settings.output_price_per_million,
        local_credentials_notice: SettingsPayload::empty().local_credentials_notice,
    }
}
```

- [ ] **Step 5: Update existing command contract tests**

In `empty_settings_payload_serializes_with_all_frontend_keys`, replace the expected key set with:

```rust
std::collections::BTreeSet::from([
    "chat_base_url",
    "chat_configured",
    "chat_model",
    "chat_provider",
    "embedding_base_url",
    "embedding_configured",
    "embedding_model",
    "embedding_provider",
    "github_configured",
    "input_price_per_million",
    "local_credentials_notice",
    "output_price_per_million",
])
```

In `settings_helper_ignores_blank_token_and_preserves_models`, add:

```rust
assert_eq!(payload.chat_provider.as_deref(), Some("openai-compatible"));
assert!(!payload.chat_configured);
assert_eq!(payload.embedding_provider.as_deref(), Some("openai-compatible"));
assert!(!payload.embedding_configured);
```

- [ ] **Step 6: Update frontend settings types**

In `frontend/src/types.ts`, replace the settings interfaces with:

```ts
export interface SettingsPayload {
  github_configured: boolean;
  chat_provider: string | null;
  chat_model: string | null;
  chat_configured: boolean;
  chat_base_url: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  embedding_configured: boolean;
  embedding_base_url: string | null;
  input_price_per_million: number | null;
  output_price_per_million: number | null;
  local_credentials_notice: string;
}

export interface SaveSettingsInput {
  github_client_id?: string | null;
  github_client_secret?: string | null;
  github_token?: string | null;
  chat_provider?: string | null;
  chat_base_url?: string | null;
  chat_api_key?: string | null;
  chat_model?: string | null;
  embedding_provider?: string | null;
  embedding_base_url?: string | null;
  embedding_api_key?: string | null;
  embedding_model?: string | null;
  input_price_per_million?: number | null;
  output_price_per_million?: number | null;
}
```

- [ ] **Step 7: Run tests for Task 1**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml command_contract --test command_contract_tests
npm run frontend:test
```

Expected: PASS.

- [ ] **Step 8: Commit Task 1**

```powershell
git add src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs frontend/src/types.ts
git commit -m "feat: expose ai settings status"
```

## Task 2: Add Rig Provider Config and Usage Mapping

**Files:**
- Modify: `src-tauri/src/ai/rig_client.rs`
- Modify: `src-tauri/src/ai/mod.rs`
- Modify: `src-tauri/tests/ai_parser_tests.rs`

- [ ] **Step 1: Write failing provider validation tests**

Add to `src-tauri/tests/ai_parser_tests.rs`:

```rust
#[test]
fn rig_chat_config_accepts_supported_providers() {
    for provider in ["openai", "openai-compatible", "anthropic"] {
        RigChatConfig {
            provider: provider.to_string(),
            base_url: None,
            api_key: "secret-key-123".to_string(),
            model: "model-name".to_string(),
            input_price_per_million: None,
            output_price_per_million: None,
        }
        .validate()
        .unwrap();
    }
}

#[test]
fn rig_chat_config_rejects_unsupported_provider() {
    let config = RigChatConfig {
        provider: "unknown".to_string(),
        base_url: None,
        api_key: "secret-key-123".to_string(),
        model: "model-name".to_string(),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let err = config.validate().unwrap_err();
    assert!(matches!(err, AppError::Config(_)));
    assert!(err.to_string().contains("unsupported chat provider"));
    assert!(!err.to_string().contains("secret-key-123"));
}
```

Update existing `RigChatConfig` literals in this test file to include:

```rust
input_price_per_million: None,
output_price_per_million: None,
```

- [ ] **Step 2: Write failing usage mapping tests**

Add to `src-tauri/tests/ai_parser_tests.rs` imports:

```rust
use startools_lib::ai::{
    map_anthropic_usage, map_openai_usage, parse_repo_analysis, RepoAnalysisInput, RigChatConfig,
};
```

Add tests:

```rust
#[test]
fn openai_usage_mapping_derives_output_tokens() {
    let usage = map_openai_usage(100, 175, Some(1.0), Some(3.0));

    assert_eq!(usage.input_tokens, Some(100));
    assert_eq!(usage.output_tokens, Some(75));
    assert_eq!(usage.total_tokens, Some(175));
    assert_eq!(usage.input_price_per_million, Some(1.0));
    assert_eq!(usage.output_price_per_million, Some(3.0));
}

#[test]
fn anthropic_usage_mapping_includes_cache_tokens() {
    let usage = map_anthropic_usage(100, Some(20), Some(5), 50, Some(1.0), Some(3.0));

    assert_eq!(usage.input_tokens, Some(125));
    assert_eq!(usage.output_tokens, Some(50));
    assert_eq!(usage.total_tokens, Some(175));
}
```

- [ ] **Step 3: Run failing AI parser tests**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml rig_chat_config_accepts_supported_providers --test ai_parser_tests
cargo test --manifest-path src-tauri/Cargo.toml openai_usage_mapping_derives_output_tokens --test ai_parser_tests
```

Expected: FAIL because fields and mapping helpers do not exist.

- [ ] **Step 4: Expand `RigChatConfig`**

In `src-tauri/src/ai/rig_client.rs`, update the struct:

```rust
#[derive(Clone)]
pub struct RigChatConfig {
    pub provider: String,
    pub base_url: Option<String>,
    pub api_key: String,
    pub model: String,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}
```

Update `Debug` to include prices and keep key redacted:

```rust
.field("input_price_per_million", &self.input_price_per_million)
.field("output_price_per_million", &self.output_price_per_million)
```

- [ ] **Step 5: Add provider validation and settings normalization**

In `src-tauri/src/ai/rig_client.rs`, add:

```rust
use crate::storage::AppSettings;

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

fn required_setting<'a>(value: Option<&'a str>, label: &str) -> AppResult<&'a str> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::Config(format!("{label} is required")))
}
```

Update `validate`:

```rust
let provider = self.provider.trim();
if !matches!(provider, "openai" | "openai-compatible" | "anthropic") {
    return Err(AppError::Config(format!(
        "unsupported chat provider '{provider}'"
    )));
}
```

- [ ] **Step 6: Add usage mapping helpers**

In `src-tauri/src/ai/rig_client.rs`, add:

```rust
use crate::domain::UsageRecord;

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
```

- [ ] **Step 7: Re-export helpers**

In `src-tauri/src/ai/mod.rs`, export:

```rust
pub use rig_client::{
    map_anthropic_usage, map_openai_usage, rig_chat_config_from_settings, RigChatConfig,
};
```

- [ ] **Step 8: Run Task 2 tests**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml --test ai_parser_tests
```

Expected: PASS.

- [ ] **Step 9: Commit Task 2**

```powershell
git add src-tauri/src/ai/rig_client.rs src-tauri/src/ai/mod.rs src-tauri/tests/ai_parser_tests.rs
git commit -m "feat: normalize rig chat provider config"
```

## Task 3: Implement Real Rig Analyzer and Chat Test Path

**Files:**
- Modify: `src-tauri/src/ai/rig_client.rs`
- Modify: `src-tauri/src/analysis/mod.rs`
- Modify: `src-tauri/src/ai/mod.rs`
- Modify: `src-tauri/tests/analysis_pipeline_tests.rs`
- Modify: `src-tauri/tests/ai_parser_tests.rs`

- [ ] **Step 1: Write failing test for provider/model usage metadata**

In `src-tauri/tests/analysis_pipeline_tests.rs`, extend `MockAnalyzer`:

```rust
struct MockAnalyzer {
    output: RepoAnalysisOutput,
    usage: Option<UsageRecord>,
    provider: &'static str,
    model: &'static str,
}
```

Return the same `AiResponse` as before.

Add test:

```rust
#[tokio::test]
async fn repository_analysis_records_provider_and_model_from_analyzer() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Provider metadata", 90),
            usage: Some(sample_usage()),
            provider: "anthropic",
            model: "claude-test",
        },
        repo_id,
    )
    .await
    .unwrap();

    let row: (String, String) = sqlx::query_as(
        "SELECT provider, model FROM usage_records ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();

    assert_eq!(row.0, "anthropic");
    assert_eq!(row.1, "claude-test");
}
```

- [ ] **Step 2: Run failing analysis metadata test**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml repository_analysis_records_provider_and_model_from_analyzer --test analysis_pipeline_tests
```

Expected: FAIL because the trait does not expose provider/model.

- [ ] **Step 3: Add provider/model to analyzer trait**

In `src-tauri/src/ai/analyzer.rs`, update the trait:

```rust
#[async_trait]
pub trait RepoAnalyzer: Send + Sync {
    fn provider(&self) -> &str;
    fn model(&self) -> &str;

    async fn analyze_repo(
        &self,
        input: RepoAnalysisInput,
    ) -> AppResult<AiResponse<RepoAnalysisOutput>>;
}
```

Update `MockAnalyzer` impls in tests:

```rust
fn provider(&self) -> &str {
    self.provider
}

fn model(&self) -> &str {
    self.model
}
```

- [ ] **Step 4: Persist provider/model in `analysis::analyze_repository`**

In `src-tauri/src/analysis/mod.rs`, replace hard-coded `"mock"` values:

```rust
provider: analyzer.provider().to_string(),
model: analyzer.model().to_string(),
```

- [ ] **Step 5: Add assistant text helper test**

In `src-tauri/tests/ai_parser_tests.rs`, import:

```rust
use rig::completion::AssistantContent;
use rig::OneOrMany;
use startools_lib::ai::assistant_text;
```

Add:

```rust
#[test]
fn assistant_text_concatenates_text_blocks() {
    let choice = OneOrMany::many(vec![
        AssistantContent::text("{\"summary\":\"one\""),
        AssistantContent::text("}"),
    ])
    .unwrap();

    assert_eq!(assistant_text(choice).unwrap(), "{\"summary\":\"one\"}");
}
```

- [ ] **Step 6: Implement assistant text helper and `RigRepoAnalyzer`**

In `src-tauri/src/ai/rig_client.rs`, add imports:

```rust
use async_trait::async_trait;
use rig::{
    completion::{AssistantContent, CompletionModel},
    providers::{anthropic, openai},
    OneOrMany,
};
use serde_json::json;

use super::{
    AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer,
    parse_repo_analysis, prompts::REPO_ANALYSIS_SYSTEM_PROMPT,
};
```

Add:

```rust
pub fn assistant_text(choice: OneOrMany<AssistantContent>) -> AppResult<String> {
    let text = choice
        .into_iter()
        .filter_map(|content| match content {
            AssistantContent::Text(text) => Some(text.text),
            AssistantContent::ToolCall(_) => None,
        })
        .collect::<Vec<_>>()
        .join("");

    if text.trim().is_empty() {
        return Err(AppError::Ai("chat model response did not contain text".to_string()));
    }

    Ok(text)
}

#[derive(Clone)]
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
                let client = openai_client(&self.config)?;
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request("Return exactly: ok")
                    .preamble("You are a health check endpoint.".to_string())
                    .temperature(0.0)
                    .send()
                    .await
                    .map_err(|err| AppError::Ai(format!("OpenAI-compatible chat request failed: {err}")))?;
                assistant_text(response.choice)
            }
            "anthropic" => {
                let client = anthropic_client(&self.config);
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request("Return exactly: ok")
                    .preamble("You are a health check endpoint.".to_string())
                    .temperature(0.0)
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
```

Add client helpers:

```rust
fn openai_client(config: &RigChatConfig) -> AppResult<openai::Client> {
    config.validate()?;
    Ok(if let Some(base_url) = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        openai::Client::from_url(config.api_key.trim(), base_url)
    } else {
        openai::Client::new(config.api_key.trim())
    })
}

fn anthropic_client(config: &RigChatConfig) -> anthropic::Client {
    let mut builder = anthropic::ClientBuilder::new(config.api_key.trim());
    if let Some(base_url) = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        builder = builder.base_url(base_url);
    }
    builder.build()
}
```

- [ ] **Step 7: Implement `RepoAnalyzer` for `RigRepoAnalyzer`**

Add:

```rust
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
                let client = openai_client(&self.config)?;
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request(prompt)
                    .preamble(REPO_ANALYSIS_SYSTEM_PROMPT.to_string())
                    .temperature(0.0)
                    .additional_params(json!({ "response_format": { "type": "json_object" } }))
                    .send()
                    .await
                    .map_err(|err| AppError::Ai(format!("OpenAI-compatible repository analysis failed: {err}")))?;
                let usage = response.raw_response.usage.as_ref().map(|usage| {
                    map_openai_usage(
                        usage.prompt_tokens,
                        usage.total_tokens,
                        self.config.input_price_per_million,
                        self.config.output_price_per_million,
                    )
                });
                let raw_usage_json = response
                    .raw_response
                    .usage
                    .as_ref()
                    .map(|usage| {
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
                let client = anthropic_client(&self.config);
                let model = client.completion_model(&self.config.model);
                let response = model
                    .completion_request(prompt)
                    .preamble(REPO_ANALYSIS_SYSTEM_PROMPT.to_string())
                    .temperature(0.0)
                    .send()
                    .await
                    .map_err(|err| AppError::Ai(format!("Anthropic repository analysis failed: {err}")))?;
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
```

- [ ] **Step 8: Re-export analyzer**

In `src-tauri/src/ai/mod.rs`, export:

```rust
pub use rig_client::{
    assistant_text, map_anthropic_usage, map_openai_usage, rig_chat_config_from_settings,
    RigChatConfig, RigRepoAnalyzer,
};
```

- [ ] **Step 9: Run Task 3 tests**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml --test ai_parser_tests
cargo test --manifest-path src-tauri/Cargo.toml --test analysis_pipeline_tests
```

Expected: PASS.

- [ ] **Step 10: Commit Task 3**

```powershell
git add src-tauri/src/ai src-tauri/src/analysis/mod.rs src-tauri/tests/ai_parser_tests.rs src-tauri/tests/analysis_pipeline_tests.rs
git commit -m "feat: add rig repository analyzer"
```

## Task 4: Add First Unanalyzed Star Selection and Commands

**Files:**
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/tests/storage_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing storage selection test**

Add to `src-tauri/tests/storage_tests.rs`:

```rust
#[tokio::test]
async fn first_unanalyzed_starred_repository_skips_existing_analysis_and_unstarred() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let first = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 1,
            owner: "octo".to_string(),
            name: "analyzed".to_string(),
            description: None,
            primary_language: Some("Rust".to_string()),
            stars: 10,
            forks: 1,
            html_url: "https://github.com/octo/analyzed".to_string(),
            is_starred: true,
        })
        .await
        .unwrap();
    let second = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 2,
            owner: "octo".to_string(),
            name: "candidate".to_string(),
            description: None,
            primary_language: Some("TypeScript".to_string()),
            stars: 20,
            forks: 2,
            html_url: "https://github.com/octo/candidate".to_string(),
            is_starred: true,
        })
        .await
        .unwrap();
    db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 3,
        owner: "octo".to_string(),
        name: "unstarred".to_string(),
        description: None,
        primary_language: None,
        stars: 30,
        forks: 3,
        html_url: "https://github.com/octo/unstarred".to_string(),
        is_starred: false,
    })
    .await
    .unwrap();
    db.upsert_repo_analysis(first, &sample_output("Already analyzed", 80))
        .await
        .unwrap();

    let repo = db
        .first_unanalyzed_starred_repository()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(repo.id, second);
    assert_eq!(repo.name, "candidate");
}
```

Add a local `sample_output` helper in `storage_tests.rs` if one does not already exist:

```rust
fn sample_output(summary: &str, quality_score: i64) -> startools_lib::ai::RepoAnalysisOutput {
    startools_lib::ai::RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["tooling".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["analysis".to_string()],
        maturity: "stable".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score,
        activity_score: 70,
        risk_level: "low".to_string(),
        risk_notes: vec![],
        adoption_suggestion: "Use when relevant".to_string(),
        alternatives_or_related: vec![],
        recommended_for: vec!["developers".to_string()],
        not_recommended_for: vec![],
    }
}
```

- [ ] **Step 2: Run failing storage test**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml first_unanalyzed_starred_repository_skips_existing_analysis_and_unstarred --test storage_tests
```

Expected: FAIL because the helper does not exist.

- [ ] **Step 3: Implement storage helper**

In `src-tauri/src/storage/repositories.rs`, add:

```rust
pub async fn first_unanalyzed_starred_repository(&self) -> AppResult<Option<Repository>> {
    let row = sqlx::query_as::<
        _,
        (
            i64,
            i64,
            i64,
            String,
            String,
            Option<String>,
            Option<String>,
            i64,
            i64,
            String,
            bool,
        ),
    >(
        r#"SELECT r.id, r.account_id, r.github_id, r.owner, r.name, r.description,
            r.primary_language, r.stars, r.forks, r.html_url, r.is_starred
        FROM repositories r
        LEFT JOIN repo_analyses a ON a.repository_id = r.id
        WHERE r.is_starred = 1 AND a.repository_id IS NULL
        ORDER BY r.id ASC
        LIMIT 1"#,
    )
    .fetch_optional(self.pool())
    .await
    .map_err(|err| AppError::Storage(format!(
        "select first unanalyzed starred repository: {err}"
    )))?;

    Ok(row.map(
        |(
            id,
            account_id,
            github_id,
            owner,
            name,
            description,
            primary_language,
            stars,
            forks,
            html_url,
            is_starred,
        )| Repository {
            id,
            account_id,
            github_id,
            owner,
            name,
            description,
            primary_language,
            stars,
            forks,
            html_url,
            is_starred,
        },
    ))
}
```

- [ ] **Step 4: Write command payload serialization tests**

Add to `src-tauri/tests/command_contract_tests.rs`:

```rust
#[test]
fn chat_test_payload_serializes_expected_keys() {
    let payload = startools_lib::commands::ChatTestPayload {
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        message: "ok".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["provider"], "openai-compatible");
    assert_eq!(json["model"], "gpt-test");
    assert_eq!(json["message"], "ok");
}

#[test]
fn analyze_repository_payload_serializes_no_work_state() {
    let payload = startools_lib::commands::AnalyzeRepositoryPayload {
        analyzed: false,
        repository_id: None,
        repository_full_name: None,
        summary: None,
        quality_score: None,
        risk_level: None,
        dashboard: DashboardPayload {
            collections_count: 0,
            repositories_count: 0,
            failed_tasks_count: 0,
            total_tokens: 0,
            estimated_cost_usd: 0.0,
        },
        message: "No unanalyzed starred repositories.".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["analyzed"], false);
    assert!(json["repository_id"].is_null());
    assert_eq!(json["message"], "No unanalyzed starred repositories.");
}
```

- [ ] **Step 5: Add command payload types and helpers**

In `src-tauri/src/commands.rs`, add imports:

```rust
use crate::ai::{rig_chat_config_from_settings, RigRepoAnalyzer};
use crate::analysis::analyze_repository;
```

Add payload structs:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatTestPayload {
    pub provider: String,
    pub model: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeRepositoryPayload {
    pub analyzed: bool,
    pub repository_id: Option<i64>,
    pub repository_full_name: Option<String>,
    pub summary: Option<String>,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub dashboard: DashboardPayload,
    pub message: String,
}
```

Add helper:

```rust
async fn chat_config_from_db(db: &Db) -> AppResult<crate::ai::RigChatConfig> {
    let settings = db
        .get_settings()
        .await?
        .ok_or_else(|| AppError::Config("AI settings are not configured".to_string()))?;
    rig_chat_config_from_settings(&settings)
}
```

- [ ] **Step 6: Implement `test_chat_model_payload`**

In `src-tauri/src/commands.rs`, add:

```rust
async fn test_chat_model_payload(db: &Db) -> AppResult<ChatTestPayload> {
    let config = chat_config_from_db(db).await?;
    let analyzer = RigRepoAnalyzer::new(config.clone());
    let message = analyzer.test_chat().await?;
    Ok(ChatTestPayload {
        provider: config.provider,
        model: config.model,
        message,
    })
}
```

- [ ] **Step 7: Implement `analyze_first_star_payload`**

In `src-tauri/src/commands.rs`, add:

```rust
async fn analyze_first_star_payload(db: &Db) -> AppResult<AnalyzeRepositoryPayload> {
    let config = chat_config_from_db(db).await?;
    let Some(repo) = db.first_unanalyzed_starred_repository().await? else {
        return Ok(AnalyzeRepositoryPayload {
            analyzed: false,
            repository_id: None,
            repository_full_name: None,
            summary: None,
            quality_score: None,
            risk_level: None,
            dashboard: load_dashboard_payload(db).await?,
            message: "No unanalyzed starred repositories.".to_string(),
        });
    };

    let repository_id = repo.id;
    let repository_full_name = format!("{}/{}", repo.owner, repo.name);
    let analyzer = RigRepoAnalyzer::new(config);
    analyze_repository(db, &analyzer, repository_id).await?;
    let analysis = db
        .get_repo_analysis(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!(
            "repository analysis {repository_id} was not saved"
        )))?;

    Ok(AnalyzeRepositoryPayload {
        analyzed: true,
        repository_id: Some(repository_id),
        repository_full_name: Some(repository_full_name),
        summary: Some(analysis.summary),
        quality_score: Some(analysis.quality_score),
        risk_level: Some(analysis.risk_level),
        dashboard: load_dashboard_payload(db).await?,
        message: "Repository analysis complete.".to_string(),
    })
}
```

- [ ] **Step 8: Register Tauri commands**

In `src-tauri/src/commands.rs`, add:

```rust
#[tauri::command]
pub async fn test_chat_model(
    state: State<'_, AppState>,
) -> Result<ChatTestPayload, CommandError> {
    test_chat_model_payload(&state.db)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to test chat model"))
}

#[tauri::command]
pub async fn analyze_first_star(
    state: State<'_, AppState>,
) -> Result<AnalyzeRepositoryPayload, CommandError> {
    analyze_first_star_payload(&state.db)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to analyze repository"))
}
```

In `src-tauri/src/lib.rs`, add to `generate_handler!`:

```rust
commands::test_chat_model,
commands::analyze_first_star,
```

- [ ] **Step 9: Run Task 4 tests**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
cargo test --manifest-path src-tauri/Cargo.toml first_unanalyzed_starred_repository --test storage_tests
cargo test --manifest-path src-tauri/Cargo.toml chat_test_payload_serializes_expected_keys --test command_contract_tests
cargo test --manifest-path src-tauri/Cargo.toml analyze_repository_payload_serializes_no_work_state --test command_contract_tests
```

Expected: PASS.

- [ ] **Step 10: Commit Task 4**

```powershell
git add src-tauri/src/storage/repositories.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/storage_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add single star analysis commands"
```

## Task 5: Add Frontend API Types and I18n Strings

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] **Step 1: Add frontend response types**

In `frontend/src/types.ts`, add:

```ts
export interface ChatTestPayload {
  provider: string;
  model: string;
  message: string;
}

export interface AnalyzeRepositoryPayload {
  analyzed: boolean;
  repository_id: number | null;
  repository_full_name: string | null;
  summary: string | null;
  quality_score: number | null;
  risk_level: string | null;
  dashboard: DashboardPayload;
  message: string;
}
```

- [ ] **Step 2: Add API helpers**

In `frontend/src/lib/api.ts`, import the new types and add:

```ts
export function testChatModel(): Promise<ChatTestPayload> {
  return invoke<ChatTestPayload>("test_chat_model");
}

export function analyzeFirstStar(): Promise<AnalyzeRepositoryPayload> {
  return invoke<AnalyzeRepositoryPayload>("analyze_first_star");
}
```

- [ ] **Step 3: Add i18n strings**

In `frontend/src/i18n/resources.ts`, under `settings`, add English keys:

```ts
aiSection: "AI",
chatProvider: "Chat provider",
openAiCompatible: "OpenAI compatible",
anthropic: "Anthropic",
chatBaseUrl: "Chat base URL",
chatApiKey: "Chat API key",
chatApiKeyConfigured: "Chat API key configured",
chatApiKeyNotConfigured: "Chat API key not configured",
chatModelName: "Chat model",
embeddingSection: "Embedding",
embeddingProvider: "Embedding provider",
embeddingBaseUrl: "Embedding base URL",
embeddingApiKey: "Embedding API key",
embeddingApiKeyConfigured: "Embedding API key configured",
embeddingApiKeyNotConfigured: "Embedding API key not configured",
embeddingModelName: "Embedding model",
embeddingDeferredNotice: "Embedding is saved now and used later for search indexing.",
inputPrice: "Input price / 1M tokens",
outputPrice: "Output price / 1M tokens",
saveAiSettings: "Save AI Settings",
savingAiSettings: "Saving...",
testChatConnection: "Test Chat Connection",
testingChatConnection: "Testing...",
analyzeFirstStar: "Analyze First Star",
analyzingFirstStar: "Analyzing...",
```

Add Simplified Chinese equivalents:

```ts
aiSection: "AI",
chatProvider: "对话服务",
openAiCompatible: "OpenAI 兼容",
anthropic: "Anthropic",
chatBaseUrl: "对话 Base URL",
chatApiKey: "对话 API Key",
chatApiKeyConfigured: "对话 API Key 已配置",
chatApiKeyNotConfigured: "对话 API Key 未配置",
chatModelName: "对话模型",
embeddingSection: "向量模型",
embeddingProvider: "向量服务",
embeddingBaseUrl: "向量 Base URL",
embeddingApiKey: "向量 API Key",
embeddingApiKeyConfigured: "向量 API Key 已配置",
embeddingApiKeyNotConfigured: "向量 API Key 未配置",
embeddingModelName: "向量模型",
embeddingDeferredNotice: "向量配置会先保存，后续用于搜索索引。",
inputPrice: "输入价格 / 百万 Token",
outputPrice: "输出价格 / 百万 Token",
saveAiSettings: "保存 AI 设置",
savingAiSettings: "保存中...",
testChatConnection: "测试对话连接",
testingChatConnection: "测试中...",
analyzeFirstStar: "分析第一个 Star",
analyzingFirstStar: "分析中...",
```

- [ ] **Step 4: Run TypeScript test/build to expose type gaps**

Run:

```powershell
npm run frontend:test
npm run frontend:build
```

Expected: May fail until `SettingsPage` props are updated in Task 6. Do not commit if failing.

## Task 6: Build AI Settings UI in `SettingsPage`

**Files:**
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] **Step 1: Write failing SettingsPage tests**

In `frontend/src/__tests__/settings-page.test.tsx`, update the sample settings:

```ts
const settings: SettingsPayload = {
  github_configured: true,
  chat_provider: "openai-compatible",
  chat_model: "gpt-4o-mini",
  chat_configured: true,
  chat_base_url: "https://api.example.test/v1",
  embedding_provider: "openai-compatible",
  embedding_model: "text-embedding-3-small",
  embedding_configured: true,
  embedding_base_url: "https://api.example.test/v1",
  input_price_per_million: 0.15,
  output_price_per_million: 0.6,
  local_credentials_notice:
    "Credentials are stored locally on this machine and are not uploaded to an application backend.",
};
```

Add test:

```ts
test("renders ai settings controls in simplified chinese", () => {
  render(
    <SettingsPage
      settings={settings}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onTestChatConnection={vi.fn()}
      onAnalyzeFirstStar={vi.fn()}
    />,
  );

  expect(screen.getByText("对话服务")).toBeInTheDocument();
  expect(screen.getByLabelText("对话模型")).toHaveValue("gpt-4o-mini");
  expect(screen.getByText("对话 API Key 已配置")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "保存 AI 设置" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "测试对话连接" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "分析第一个 Star" })).toBeInTheDocument();
});

test("does not send unchanged empty api key fields when saving ai settings", async () => {
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();

  render(
    <SettingsPage
      settings={settings}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      isAnalyzingFirstStar={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={onSaveAiSettings}
      onTestChatConnection={vi.fn()}
      onAnalyzeFirstStar={vi.fn()}
    />,
  );

  await user.click(screen.getByRole("button", { name: "保存 AI 设置" }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      chat_provider: "openai-compatible",
      chat_model: "gpt-4o-mini",
      embedding_model: "text-embedding-3-small",
    }),
  );
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("chat_api_key");
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("embedding_api_key");
});
```

- [ ] **Step 2: Run failing SettingsPage tests**

Run:

```powershell
npm --prefix frontend exec vitest run src/__tests__/settings-page.test.tsx
```

Expected: FAIL because props and controls do not exist.

- [ ] **Step 3: Expand `SettingsPageProps`**

In `frontend/src/components/SettingsPage.tsx`, import `SaveSettingsInput`:

```ts
import { useEffect, useState } from "react";
import type { SaveSettingsInput, SettingsPayload } from "../types";
```

Add props:

```ts
isSavingAiSettings: boolean;
isTestingChat: boolean;
isAnalyzingFirstStar: boolean;
onSaveAiSettings: (input: SaveSettingsInput) => void;
onTestChatConnection: () => void;
onAnalyzeFirstStar: () => void;
```

- [ ] **Step 4: Add local form state**

Inside `SettingsPage`, add:

```ts
const [chatProvider, setChatProvider] = useState(settings.chat_provider ?? "openai-compatible");
const [chatBaseUrl, setChatBaseUrl] = useState(settings.chat_base_url ?? "");
const [chatApiKey, setChatApiKey] = useState("");
const [chatModel, setChatModel] = useState(settings.chat_model ?? "");
const [embeddingProvider, setEmbeddingProvider] = useState(settings.embedding_provider ?? "openai-compatible");
const [embeddingBaseUrl, setEmbeddingBaseUrl] = useState(settings.embedding_base_url ?? "");
const [embeddingApiKey, setEmbeddingApiKey] = useState("");
const [embeddingModel, setEmbeddingModel] = useState(settings.embedding_model ?? "");
const [inputPrice, setInputPrice] = useState(settings.input_price_per_million?.toString() ?? "");
const [outputPrice, setOutputPrice] = useState(settings.output_price_per_million?.toString() ?? "");
```

Add a sync effect:

```ts
useEffect(() => {
  setChatProvider(settings.chat_provider ?? "openai-compatible");
  setChatBaseUrl(settings.chat_base_url ?? "");
  setChatModel(settings.chat_model ?? "");
  setEmbeddingProvider(settings.embedding_provider ?? "openai-compatible");
  setEmbeddingBaseUrl(settings.embedding_base_url ?? "");
  setEmbeddingModel(settings.embedding_model ?? "");
  setInputPrice(settings.input_price_per_million?.toString() ?? "");
  setOutputPrice(settings.output_price_per_million?.toString() ?? "");
}, [settings]);
```

- [ ] **Step 5: Add save payload builder**

Add helper in component:

```ts
function numberOrNull(value: string): number | null {
  const trimmed = value.trim();
  if (!trimmed) {
    return null;
  }
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

function handleSaveAiSettings() {
  const input: SaveSettingsInput = {
    chat_provider: chatProvider,
    chat_base_url: chatBaseUrl.trim() || null,
    chat_model: chatModel.trim() || null,
    embedding_provider: embeddingProvider,
    embedding_base_url: embeddingBaseUrl.trim() || null,
    embedding_model: embeddingModel.trim() || null,
    input_price_per_million: numberOrNull(inputPrice),
    output_price_per_million: numberOrNull(outputPrice),
  };

  if (chatApiKey.trim()) {
    input.chat_api_key = chatApiKey.trim();
  }
  if (embeddingApiKey.trim()) {
    input.embedding_api_key = embeddingApiKey.trim();
  }

  onSaveAiSettings(input);
}
```

- [ ] **Step 6: Render compact AI form**

Below language and GitHub buttons, add a new section:

```tsx
<div className="space-y-3 border-t pt-4">
  <h3 className="text-sm font-semibold">{t("settings.aiSection")}</h3>
  <label className="grid gap-1 text-sm">
    <span className="text-muted-foreground">{t("settings.chatProvider")}</span>
    <select className="rounded-md border bg-background px-3 py-2" value={chatProvider} onChange={(event) => setChatProvider(event.target.value)}>
      <option value="openai-compatible">{t("settings.openAiCompatible")}</option>
      <option value="anthropic">{t("settings.anthropic")}</option>
    </select>
  </label>
  <label className="grid gap-1 text-sm">
    <span className="text-muted-foreground">{t("settings.chatBaseUrl")}</span>
    <input className="rounded-md border bg-background px-3 py-2" value={chatBaseUrl} onChange={(event) => setChatBaseUrl(event.target.value)} />
  </label>
  <label className="grid gap-1 text-sm">
    <span className="text-muted-foreground">{t("settings.chatApiKey")}</span>
    <input className="rounded-md border bg-background px-3 py-2" type="password" value={chatApiKey} onChange={(event) => setChatApiKey(event.target.value)} />
    <span className="text-xs text-muted-foreground">
      {settings.chat_configured ? t("settings.chatApiKeyConfigured") : t("settings.chatApiKeyNotConfigured")}
    </span>
  </label>
  <label className="grid gap-1 text-sm">
    <span className="text-muted-foreground">{t("settings.chatModelName")}</span>
    <input className="rounded-md border bg-background px-3 py-2" value={chatModel} onChange={(event) => setChatModel(event.target.value)} />
  </label>
  <div className="grid gap-2 sm:grid-cols-2">
    <label className="grid gap-1 text-sm">
      <span className="text-muted-foreground">{t("settings.inputPrice")}</span>
      <input className="rounded-md border bg-background px-3 py-2" inputMode="decimal" value={inputPrice} onChange={(event) => setInputPrice(event.target.value)} />
    </label>
    <label className="grid gap-1 text-sm">
      <span className="text-muted-foreground">{t("settings.outputPrice")}</span>
      <input className="rounded-md border bg-background px-3 py-2" inputMode="decimal" value={outputPrice} onChange={(event) => setOutputPrice(event.target.value)} />
    </label>
  </div>
  <h3 className="text-sm font-semibold">{t("settings.embeddingSection")}</h3>
  <p className="text-xs text-muted-foreground">{t("settings.embeddingDeferredNotice")}</p>
  {/* Render embedding provider/base url/api key/model with the same label/input pattern. */}
  <div className="grid gap-2">
    <button className="rounded-md border px-3 py-2 text-sm" disabled={isSavingAiSettings} onClick={handleSaveAiSettings} type="button">
      {isSavingAiSettings ? t("settings.savingAiSettings") : t("settings.saveAiSettings")}
    </button>
    <button className="rounded-md border px-3 py-2 text-sm" disabled={isTestingChat || !chatProvider.trim() || !chatModel.trim()} onClick={onTestChatConnection} type="button">
      {isTestingChat ? t("settings.testingChatConnection") : t("settings.testChatConnection")}
    </button>
    <button className="rounded-md border px-3 py-2 text-sm" disabled={isAnalyzingFirstStar || !settings.chat_configured} onClick={onAnalyzeFirstStar} type="button">
      {isAnalyzingFirstStar ? t("settings.analyzingFirstStar") : t("settings.analyzeFirstStar")}
    </button>
  </div>
</div>
```

When implementing the embedding controls, use these labels:

- `settings.embeddingProvider`
- `settings.embeddingBaseUrl`
- `settings.embeddingApiKey`
- `settings.embeddingModelName`

- [ ] **Step 7: Run SettingsPage tests**

Run:

```powershell
npm --prefix frontend exec vitest run src/__tests__/settings-page.test.tsx
```

Expected: PASS.

- [ ] **Step 8: Commit Task 6**

```powershell
git add frontend/src/components/SettingsPage.tsx frontend/src/__tests__/settings-page.test.tsx frontend/src/i18n/resources.ts frontend/src/types.ts frontend/src/lib/api.ts
git commit -m "feat: add ai settings controls"
```

## Task 7: Wire App Handlers and Full Verification

**Files:**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `scripts/e2e-smoke.mjs`

- [ ] **Step 1: Add App-level i18n strings**

In `frontend/src/i18n/resources.ts`, under `app`, add English:

```ts
savingAiSettings: "Saving AI settings",
aiSettingsSaved: "AI settings saved",
testingChatConnection: "Testing chat connection",
chatConnectionSucceeded: "Chat connection succeeded for {{provider}} / {{model}}",
chatConnectionFailed: "Chat connection failed",
analyzingFirstStar: "Analyzing first synced Star",
repositoryAnalysisComplete: "Analyzed {{name}}",
noRepositoriesToAnalyze: "No unanalyzed starred repositories.",
repositoryAnalysisFailed: "Repository analysis failed",
```

Add Simplified Chinese:

```ts
savingAiSettings: "正在保存 AI 设置",
aiSettingsSaved: "AI 设置已保存",
testingChatConnection: "正在测试对话连接",
chatConnectionSucceeded: "对话连接测试成功：{{provider}} / {{model}}",
chatConnectionFailed: "对话连接测试失败",
analyzingFirstStar: "正在分析第一个已同步 Star",
repositoryAnalysisComplete: "已完成分析：{{name}}",
noRepositoriesToAnalyze: "没有待分析的已标星仓库。",
repositoryAnalysisFailed: "仓库分析失败",
```

- [ ] **Step 2: Update App demo settings**

In `frontend/src/App.tsx`, update `demoSettings` with all new fields:

```ts
const demoSettings: SettingsPayload = {
  github_configured: false,
  chat_provider: null,
  chat_model: null,
  chat_configured: false,
  chat_base_url: null,
  embedding_provider: null,
  embedding_model: null,
  embedding_configured: false,
  embedding_base_url: null,
  input_price_per_million: null,
  output_price_per_million: null,
  local_credentials_notice:
    "Credentials are stored locally on this machine and are not uploaded to an application backend.",
};
```

- [ ] **Step 3: Add App state and API imports**

In `frontend/src/App.tsx`, import:

```ts
analyzeFirstStar,
saveSettings,
testChatModel,
```

Add state:

```ts
const [isSavingAiSettings, setIsSavingAiSettings] = useState(false);
const [isTestingChat, setIsTestingChat] = useState(false);
const [isAnalyzingFirstStar, setIsAnalyzingFirstStar] = useState(false);
```

- [ ] **Step 4: Add App handlers**

In `frontend/src/App.tsx`, add:

```ts
async function handleSaveAiSettings(input: SaveSettingsInput) {
  if (!tauriRuntime) {
    setStatusMessage({ key: "app.syncDesktopOnly" });
    return;
  }
  setIsSavingAiSettings(true);
  setCurrentStage({ key: "app.savingAiSettings" });
  try {
    const nextSettings = await saveSettings(input);
    setSettings(nextSettings);
    setStatusMessage({ key: "app.aiSettingsSaved" });
  } catch (error) {
    setStatusMessage(getErrorMessage(error));
  } finally {
    setIsSavingAiSettings(false);
  }
}

async function handleTestChatConnection() {
  if (!tauriRuntime) {
    setStatusMessage({ key: "app.syncDesktopOnly" });
    return;
  }
  setIsTestingChat(true);
  setCurrentStage({ key: "app.testingChatConnection" });
  try {
    const result = await testChatModel();
    setStatusMessage({
      key: "app.chatConnectionSucceeded",
      values: { provider: result.provider, model: result.model },
    });
  } catch (error) {
    setCurrentStage({ key: "app.chatConnectionFailed" });
    setStatusMessage(getErrorMessage(error));
  } finally {
    setIsTestingChat(false);
  }
}

async function handleAnalyzeFirstStar() {
  if (!tauriRuntime) {
    setStatusMessage({ key: "app.syncDesktopOnly" });
    return;
  }
  setIsAnalyzingFirstStar(true);
  setCurrentStage({ key: "app.analyzingFirstStar" });
  try {
    const result = await analyzeFirstStar();
    setDashboard(result.dashboard);
    if (result.analyzed && result.repository_full_name) {
      setCurrentStage({
        key: "app.repositoryAnalysisComplete",
        values: { name: result.repository_full_name },
      });
      setStatusMessage(result.summary ?? result.message);
    } else {
      setStatusMessage({ key: "app.noRepositoriesToAnalyze" });
    }
  } catch (error) {
    setCurrentStage({ key: "app.repositoryAnalysisFailed" });
    setStatusMessage(getErrorMessage(error));
  } finally {
    setIsAnalyzingFirstStar(false);
  }
}
```

Add `SaveSettingsInput` to type imports.

- [ ] **Step 5: Pass new props to `SettingsPage`**

In `frontend/src/App.tsx`, add:

```tsx
isSavingAiSettings={isSavingAiSettings}
isTestingChat={isTestingChat}
isAnalyzingFirstStar={isAnalyzingFirstStar}
onSaveAiSettings={handleSaveAiSettings}
onTestChatConnection={handleTestChatConnection}
onAnalyzeFirstStar={handleAnalyzeFirstStar}
```

- [ ] **Step 6: Update App test fixture**

In `frontend/src/App.test.tsx`, if settings payload mocks are defined, include all new settings fields. Add assertion:

```ts
expect(screen.getByRole("button", { name: "保存 AI 设置" })).toBeInTheDocument();
expect(screen.getByRole("button", { name: "测试对话连接" })).toBeInTheDocument();
```

- [ ] **Step 7: Update smoke script if static file checks need new commands**

In `scripts/e2e-smoke.mjs`, ensure it still checks the frontend and Tauri command entry points. If it lists command names explicitly, add:

```js
"test_chat_model",
"analyze_first_star",
```

- [ ] **Step 8: Run full verification**

Run:

```powershell
npm run frontend:test
npm run frontend:build
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
npm run tauri:test
npm run smoke
```

Expected: all commands PASS.

- [ ] **Step 9: Commit Task 7**

```powershell
git add frontend/src/App.tsx frontend/src/App.test.tsx frontend/src/i18n/resources.ts scripts/e2e-smoke.mjs
git commit -m "feat: wire single star analysis ui"
```

## Task 8: Manual Desktop Smoke and Final Branch Check

**Files:**
- No source edits expected unless verification exposes a bug.

- [ ] **Step 1: Start dev app from the feature worktree**

Run:

```powershell
$workdir = 'F:\Workspace\AiCoding\startools\.worktrees\ai-single-repo-analysis'
$logsDir = Join-Path $workdir '.logs'
New-Item -ItemType Directory -Force -Path $logsDir | Out-Null
Get-CimInstance Win32_Process | Where-Object { ($_.Name -in @('startools.exe','node.exe','npm.cmd','cmd.exe')) -and ($_.CommandLine -like "*$workdir*" -or $_.ExecutablePath -like "*$workdir*") } | ForEach-Object { try { Stop-Process -Id $_.ProcessId -Force -ErrorAction Stop } catch {} }
$outLog = Join-Path $logsDir 'tauri-dev.out.log'
$errLog = Join-Path $logsDir 'tauri-dev.err.log'
if (Test-Path $outLog) { Remove-Item $outLog -Force }
if (Test-Path $errLog) { Remove-Item $errLog -Force }
Start-Process -FilePath 'cmd.exe' -ArgumentList '/c','npm run dev' -WorkingDirectory $workdir -RedirectStandardOutput $outLog -RedirectStandardError $errLog
Start-Sleep -Seconds 25
```

- [ ] **Step 2: Verify local page responds**

Run:

```powershell
try { (Invoke-WebRequest -Uri 'http://localhost:5173' -UseBasicParsing -TimeoutSec 5).StatusCode } catch { $_.Exception.Message }
Get-Process startools -ErrorAction SilentlyContinue | Select-Object Id,ProcessName,StartTime
```

Expected: HTTP `200` and one `startools` process.

- [ ] **Step 3: Use Playwright snapshot**

Open `http://localhost:5173` and verify:

- Settings includes AI controls in the active locale.
- GitHub internal OAuth fields remain hidden.
- Language switch still works.
- Analyze First Star button is disabled until chat is configured.

- [ ] **Step 4: Final git status**

Run:

```powershell
git status --short
git log --oneline --decorate -n 5
```

Expected: clean worktree after final commits.

- [ ] **Step 5: Finish branch**

Use `superpowers:verification-before-completion`, then `superpowers:finishing-a-development-branch`.

Expected final report includes:

- Branch name.
- Commit list.
- Verification commands and pass/fail status.
- Dev app URL.
