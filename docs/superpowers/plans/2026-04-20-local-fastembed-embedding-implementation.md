# Local FastEmbed Embedding Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a local `fastembed-rs` semantic retrieval path with `intfloat/multilingual-e5-small` as the default embedding model, while keeping cloud chat analysis unchanged.

**Architecture:** Keep the existing `AnalyzeRepo -> BuildRepoVectorIndex -> AI Finder` task chain intact and swap the vector-generation backend from “OpenAI-compatible only” to a provider-based model. Introduce a local `FastEmbedVectorStore`, route settings through a shared vector-store factory, and keep LanceDB as the single vector persistence layer for both local and remote embeddings.

**Tech Stack:** Rust (`fastembed`, LanceDB, Tauri, Tokio, SQLx), TypeScript/React 19, Vite, react-i18next, Vitest.

---

## File Structure

- Create: `src-tauri/src/search/fastembed_store.rs`
  - Local embedding provider implementation, model-name resolution, E5 prefix helpers, raw-vector LanceDB search.
- Create: `src-tauri/src/search/vector_store_factory.rs`
  - Shared provider-aware construction for `Arc<dyn VectorStore>` from `AppSettings`.
- Create: `src-tauri/tests/local_fastembed_store_tests.rs`
  - Unit/integration tests for model resolution, local-config validation, and fake-backend upsert/search.
- Create: `src-tauri/tests/vector_store_factory_tests.rs`
  - Tests for provider selection rules and “local provider does not require API key”.
- Modify: `src-tauri/Cargo.toml`
  - Add `fastembed` and any test-only dependency needed for temporary LanceDB directories.
- Modify: `src-tauri/src/search/mod.rs`
  - Export the new local store and factory helpers.
- Modify: `src-tauri/src/commands.rs`
  - Reuse shared vector-store factory in command paths and fix `embedding_configured` semantics for local mode.
- Modify: `src-tauri/src/tasks/runner.rs`
  - Reuse shared vector-store factory in the background worker.
- Modify: `frontend/src/components/SettingsPage.tsx`
  - Convert embedding settings into a mode-oriented “Local model / OpenAI-compatible API” UI.
- Modify: `frontend/src/__tests__/settings-page.test.tsx`
  - Add local-mode rendering tests and save-payload expectations.
- Modify: `frontend/src/i18n/resources.ts`
  - Add English and Simplified Chinese copy for local semantic search and first-run model download notice.

## Task 1: Add Local Embedding Dependency And Config Parsing

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/search/fastembed_store.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Test: `src-tauri/tests/local_fastembed_store_tests.rs`

- [ ] **Step 1: Write the failing Rust tests for local provider parsing**

Create `src-tauri/tests/local_fastembed_store_tests.rs` with parser-level tests that do not download any real model:

```rust
use startools_lib::search::fastembed_store::{
    default_local_embedding_model,
    local_embedding_requires_api_key,
    resolve_fastembed_model,
};

#[test]
fn local_fastembed_defaults_to_multilingual_e5_small() {
    assert_eq!(
        default_local_embedding_model(),
        "intfloat/multilingual-e5-small"
    );
}

#[test]
fn local_fastembed_provider_does_not_require_api_key() {
    assert!(!local_embedding_requires_api_key("local-fastembed"));
    assert!(local_embedding_requires_api_key("openai-compatible"));
}

#[test]
fn local_fastembed_resolves_supported_model_names() {
    let model = resolve_fastembed_model("intfloat/multilingual-e5-small").unwrap();
    assert_eq!(model.to_string(), "intfloat/multilingual-e5-small");
}

#[test]
fn local_fastembed_rejects_unknown_model_name() {
    let error = resolve_fastembed_model("not-a-real-model").unwrap_err();
    assert!(error.to_string().contains("unsupported local embedding model"));
}
```

- [ ] **Step 2: Run the parser tests and verify they fail**

Run:

```bash
cargo test --test local_fastembed_store_tests
```

Expected: compile failure because `fastembed_store` and its helper functions do not exist yet.

- [ ] **Step 3: Add the dependency and minimal parsing implementation**

Update `src-tauri/Cargo.toml` dependencies:

```toml
[dependencies]
fastembed = { version = "=5.13.2", default-features = false, features = ["ort-download-binaries-rustls-tls", "hf-hub-rustls-tls"] }
```

If a temp directory helper is needed for later LanceDB tests, add:

```toml
[dev-dependencies]
tempfile = "3"
```

Create `src-tauri/src/search/fastembed_store.rs` with the initial public helpers:

```rust
use fastembed::EmbeddingModel;

use crate::error::{AppError, AppResult};

pub const DEFAULT_LOCAL_EMBEDDING_MODEL: &str = "intfloat/multilingual-e5-small";

pub fn default_local_embedding_model() -> &'static str {
    DEFAULT_LOCAL_EMBEDDING_MODEL
}

pub fn local_embedding_requires_api_key(provider: &str) -> bool {
    !matches!(provider.trim(), "local-fastembed" | "local_fastembed")
}

pub fn resolve_fastembed_model(model: &str) -> AppResult<EmbeddingModel> {
    match model.trim() {
        "intfloat/multilingual-e5-small" => Ok(EmbeddingModel::MultilingualE5Small),
        "intfloat/multilingual-e5-base" => Ok(EmbeddingModel::MultilingualE5Base),
        "BAAI/bge-m3" => Ok(EmbeddingModel::BGEM3),
        "Alibaba-NLP/gte-base-en-v1.5" => Ok(EmbeddingModel::GTEBaseENV15),
        other => Err(AppError::Config(format!(
            "unsupported local embedding model '{other}'"
        ))),
    }
}
```

Export the module from `src-tauri/src/search/mod.rs`:

```rust
pub mod fastembed_store;
pub use fastembed_store::{
    default_local_embedding_model, local_embedding_requires_api_key, FastEmbedVectorStore,
};
```

- [ ] **Step 4: Run the parser tests again and verify they pass**

Run:

```bash
cargo test --test local_fastembed_store_tests
```

Expected: PASS for the four parser-level tests.

- [ ] **Step 5: Commit the dependency and parsing baseline**

```bash
git add src-tauri/Cargo.toml src-tauri/src/search/mod.rs src-tauri/src/search/fastembed_store.rs src-tauri/tests/local_fastembed_store_tests.rs
git commit -m "feat: add local fastembed model parsing"
```

## Task 2: Implement Local FastEmbed Vector Store And Raw LanceDB Search

**Files:**
- Modify: `src-tauri/src/search/fastembed_store.rs`
- Test: `src-tauri/tests/local_fastembed_store_tests.rs`

- [ ] **Step 1: Write the failing local vector-store tests with a fake embedder**

Extend `src-tauri/tests/local_fastembed_store_tests.rs` with an end-to-end local-store test that does not download a real model:

```rust
use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use tempfile::tempdir;

use startools_lib::error::{AppError, AppResult};
use startools_lib::search::fastembed_store::{FastEmbedVectorStore, LocalEmbeddingBackend};
use startools_lib::search::{VectorStore, VectorStoreConfig, VectorUpsert};

#[derive(Clone)]
struct FakeBackend {
    responses: Arc<Mutex<Vec<Vec<Vec<f32>>>>>,
}

impl FakeBackend {
    fn new(responses: Vec<Vec<Vec<f32>>>) -> Self {
        Self {
            responses: Arc::new(Mutex::new(responses)),
        }
    }
}

#[async_trait]
impl LocalEmbeddingBackend for FakeBackend {
    async fn embed(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f32>>> {
        assert!(!texts.is_empty());
        let response = self.responses
            .lock()
            .map_err(|err| AppError::Search(format!("lock fake backend: {err}")))?
            .remove(0);
        Ok(response)
    }
}

#[tokio::test]
async fn fastembed_vector_store_upserts_and_searches_lancedb() {
    let temp = tempdir().unwrap();
    let backend = Arc::new(FakeBackend::new(vec![
        vec![vec![0.1, 0.2, 0.3]],
        vec![vec![0.1, 0.2, 0.3]],
    ]));
    let store = FastEmbedVectorStore::new_with_backend(
        temp.path().to_string_lossy().to_string(),
        VectorStoreConfig {
            provider: "local-fastembed".to_string(),
            base_url: None,
            api_key: String::new(),
            model: "intfloat/multilingual-e5-small".to_string(),
        },
        backend,
    );

    store
        .upsert_text(VectorUpsert {
            vector_doc_id: "repository:44:repo_analysis_summary".to_string(),
            text: "Repository: tauri-apps/tauri".to_string(),
            entity_type: "repository".to_string(),
            entity_id: 44,
            document_kind: "repo_analysis_summary".to_string(),
        })
        .await
        .unwrap();

    let hits = store.search("rust desktop framework", 5).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].vector_doc_id, "repository:44:repo_analysis_summary");
}
```

- [ ] **Step 2: Run the local-store tests and verify they fail**

Run:

```bash
cargo test --test local_fastembed_store_tests fastembed_vector_store_upserts_and_searches_lancedb -- --exact
```

Expected: compile failure because `FastEmbedVectorStore`, `LocalEmbeddingBackend`, and raw-vector LanceDB search are not implemented.

- [ ] **Step 3: Implement the local store with E5 prefixes, shared runtime cache, and raw-vector LanceDB search**

In `src-tauri/src/search/fastembed_store.rs`, add:

```rust
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use arrow_array::{Float32Array, RecordBatch};
use async_trait::async_trait;
use fastembed::{TextEmbedding, TextInitOptions};
use futures::TryStreamExt;
use lancedb::query::Select;
use lance_index::vector::DIST_COL;

use crate::error::{AppError, AppResult};
use crate::search::lancedb_store::{
    embedding_values, upsert_batch, VectorSearchHit, VectorStore, VectorStoreConfig, VectorUpsert,
    DOCUMENTS_TABLE, VECTOR_DOC_ID_COLUMN,
};

#[async_trait]
pub trait LocalEmbeddingBackend: Send + Sync {
    async fn embed(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f32>>>;
}

#[derive(Clone)]
struct FastEmbedRuntime {
    inner: Arc<Mutex<TextEmbedding>>,
}

static MODEL_CACHE: OnceLock<Mutex<HashMap<String, Arc<Mutex<TextEmbedding>>>>> = OnceLock::new();

fn to_passage_input(text: &str) -> String {
    format!("passage: {}", text.trim())
}

fn to_query_input(text: &str) -> String {
    format!("query: {}", text.trim())
}
```

Use `tokio::task::spawn_blocking` inside the production backend so sync ONNX work does not block the async runtime:

```rust
let inputs = texts;
let runtime = self.inner.clone();
let embeddings = tokio::task::spawn_blocking(move || {
    let mut guard = runtime.lock().map_err(|err| anyhow::anyhow!("{err}"))?;
    let vectors = guard.embed(inputs, None)?;
    Ok::<_, anyhow::Error>(
        vectors
            .into_iter()
            .map(|embedding| embedding.into_iter().map(|value| value as f32).collect())
            .collect::<Vec<Vec<f32>>>()
    )
})
.await
.map_err(|err| AppError::Search(format!("join local embedding task: {err}")))?
.map_err(|err| AppError::Search(format!("generate local embedding: {err}")))?;
```

Search LanceDB with the raw query vector instead of `rig-lancedb`:

```rust
let batches: Vec<RecordBatch> = table
    .query()
    .nearest_to(query_vector.as_slice())
    .map_err(|err| AppError::Search(format!("prepare local vector query: {err}")))?
    .select(Select::columns(&[VECTOR_DOC_ID_COLUMN, DIST_COL]))
    .limit(limit)
    .execute()
    .await
    .map_err(|err| AppError::Search(format!("execute local vector query: {err}")))?
    .try_collect()
    .await
    .map_err(|err| AppError::Search(format!("collect local vector query: {err}")))?;

let mut hits = Vec::new();
for batch in batches {
    let ids = batch[VECTOR_DOC_ID_COLUMN]
        .as_any()
        .downcast_ref::<arrow_array::StringArray>()
        .ok_or_else(|| AppError::Search("vector_doc_id column type mismatch".to_string()))?;
    let distances = batch[DIST_COL]
        .as_any()
        .downcast_ref::<Float32Array>()
        .ok_or_else(|| AppError::Search("distance column type mismatch".to_string()))?;
    for index in 0..batch.num_rows() {
        hits.push(VectorSearchHit {
            vector_doc_id: ids.value(index).to_string(),
            score: Some(distances.value(index)),
        });
    }
}
```

Keep the write path identical to the existing store:

1. embed the text,
2. ensure the LanceDB table exists,
3. write the record batch,
4. let `repository_indexer.rs` keep writing `vector_documents`.

- [ ] **Step 4: Run the Rust tests and verify local-store behavior passes**

Run:

```bash
cargo test --test local_fastembed_store_tests
```

Expected: PASS for parser tests and the fake-backend LanceDB upsert/search test.

- [ ] **Step 5: Commit the local vector-store implementation**

```bash
git add src-tauri/src/search/fastembed_store.rs src-tauri/tests/local_fastembed_store_tests.rs
git commit -m "feat: add local fastembed vector store"
```

## Task 3: Wire Provider-Aware Vector Store Selection Into Commands And Task Worker

**Files:**
- Create: `src-tauri/src/search/vector_store_factory.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/vector_store_factory_tests.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing factory and settings-payload tests**

Create `src-tauri/tests/vector_store_factory_tests.rs`:

```rust
use startools_lib::search::vector_store_factory::build_vector_store_from_settings;
use startools_lib::storage::AppSettings;

fn empty_settings() -> AppSettings {
    AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }
}

#[test]
fn local_fastembed_factory_accepts_model_without_api_key() {
    let settings = AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    };

    let store = build_vector_store_from_settings(Some(&settings), "memory://ignored").unwrap();
    assert!(store.is_some());
}

#[test]
fn openai_embedding_factory_still_requires_api_key() {
    let settings = AppSettings {
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_model: Some("text-embedding-3-small".to_string()),
        embedding_api_key: None,
        ..empty_settings()
    };

    let store = build_vector_store_from_settings(Some(&settings), "memory://ignored").unwrap();
    assert!(store.is_none());
}
```

Extend `src-tauri/tests/command_contract_tests.rs` with:

```rust
#[tokio::test]
async fn settings_helper_marks_local_fastembed_as_configured_without_api_key() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: None,
        chat_api_key: Some("sk-chat".to_string()),
        chat_model: Some("qwen3.6-plus".to_string()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    let payload = load_settings_payload(&db).await.unwrap();
    assert_eq!(payload.embedding_provider.as_deref(), Some("local-fastembed"));
    assert!(payload.embedding_configured);
}
```

- [ ] **Step 2: Run the backend tests and verify they fail**

Run:

```bash
cargo test --test vector_store_factory_tests
cargo test --test command_contract_tests settings_helper_marks_local_fastembed_as_configured_without_api_key -- --exact
```

Expected: failures because the factory module does not exist and `embedding_configured` still requires an API key.

- [ ] **Step 3: Implement shared provider-aware vector-store construction and update settings semantics**

Create `src-tauri/src/search/vector_store_factory.rs`:

```rust
use std::sync::Arc;

use crate::error::AppResult;
use crate::search::{FastEmbedVectorStore, LanceDbVectorStore, VectorStore, VectorStoreConfig};
use crate::storage::AppSettings;

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

pub fn build_vector_store_from_settings(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    let Some(settings) = settings else {
        return Ok(None);
    };

    let Some(provider) = non_empty(settings.embedding_provider.as_deref()) else {
        return Ok(None);
    };
    let Some(model) = non_empty(settings.embedding_model.as_deref()) else {
        return Ok(None);
    };

    match provider {
        "local-fastembed" | "local_fastembed" => Ok(Some(Arc::new(FastEmbedVectorStore::new(
            vector_db_path.to_string(),
            VectorStoreConfig {
                provider: provider.to_string(),
                base_url: None,
                api_key: String::new(),
                model: model.to_string(),
            },
        )))),
        "openai" | "openai-compatible" | "openai_compatible" => {
            let Some(api_key) = non_empty(settings.embedding_api_key.as_deref()) else {
                return Ok(None);
            };
            Ok(Some(Arc::new(LanceDbVectorStore::new(
                vector_db_path.to_string(),
                VectorStoreConfig {
                    provider: provider.to_string(),
                    base_url: settings.embedding_base_url.clone(),
                    api_key: api_key.to_string(),
                    model: model.to_string(),
                },
            ))))
        }
        _ => Ok(None),
    }
}
```

Export it from `src-tauri/src/search/mod.rs`:

```rust
pub mod vector_store_factory;
pub use vector_store_factory::build_vector_store_from_settings;
```

Replace the duplicated builder logic in:

- `src-tauri/src/commands.rs`
- `src-tauri/src/tasks/runner.rs`

with calls to `build_vector_store_from_settings`.

Update `load_settings_payload` in `src-tauri/src/commands.rs`:

```rust
let embedding_provider = settings.embedding_provider.as_deref().map(str::trim);
let embedding_model = settings.embedding_model.as_deref().map(str::trim);
let embedding_api_key = settings.embedding_api_key.as_deref().map(str::trim);

let embedding_configured = match embedding_provider {
    Some("local-fastembed") | Some("local_fastembed") => {
        embedding_model.is_some_and(|value| !value.is_empty())
    }
    Some(_) => {
        embedding_model.is_some_and(|value| !value.is_empty())
            && embedding_api_key.is_some_and(|value| !value.is_empty())
    }
    None => false,
};
```

- [ ] **Step 4: Run the backend tests and verify they pass**

Run:

```bash
cargo test --test vector_store_factory_tests
cargo test --test command_contract_tests settings_helper_marks_local_fastembed_as_configured_without_api_key -- --exact
cargo test --test task_runner_tests
```

Expected: PASS, including the existing task-runner tests.

- [ ] **Step 5: Commit the provider-aware backend wiring**

```bash
git add src-tauri/src/search/mod.rs src-tauri/src/search/vector_store_factory.rs src-tauri/src/commands.rs src-tauri/src/tasks/runner.rs src-tauri/tests/vector_store_factory_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: wire local embedding provider into backend"
```

## Task 4: Update Settings UI For Local Semantic Search

**Files:**
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write the failing frontend tests for local-mode rendering**

Add two tests to `frontend/src/__tests__/settings-page.test.tsx`:

```tsx
test("shows local semantic search notice and hides API credential inputs in local mode", () => {
  render(
    <SettingsPage
      settings={{
        ...configuredSettings,
        embedding_provider: "local-fastembed",
        embedding_model: "intfloat/multilingual-e5-small",
        embedding_configured: true,
        embedding_base_url: null,
      }}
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

  expect(screen.getByText(/首次使用会下载本地检索模型/)).toBeInTheDocument();
  expect(screen.queryByLabelText(/向量 API Key/)).not.toBeInTheDocument();
  expect(screen.queryByLabelText(/向量接口地址/)).not.toBeInTheDocument();
});

test("saves local-fastembed semantic search settings without embedding api credentials", async () => {
  const onSaveAiSettings = vi.fn();
  const user = userEvent.setup();
  render(
    <SettingsPage
      settings={{
        ...configuredSettings,
        embedding_provider: "local-fastembed",
        embedding_model: "intfloat/multilingual-e5-small",
        embedding_configured: true,
        embedding_base_url: null,
      }}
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

  await user.click(screen.getByRole("button", { name: /保存 AI 设置/ }));

  expect(onSaveAiSettings).toHaveBeenCalledWith(
    expect.objectContaining({
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-small",
    }),
  );
  expect(onSaveAiSettings.mock.calls[0][0]).not.toHaveProperty("embedding_api_key");
});
```

- [ ] **Step 2: Run the frontend settings tests and verify they fail**

Run:

```bash
npx vitest run src/__tests__/settings-page.test.tsx
```

Expected: FAIL because the current UI always shows the embedding API fields and has no local-mode copy.

- [ ] **Step 3: Implement the mode-oriented settings UI and i18n**

Update `frontend/src/components/SettingsPage.tsx`:

```tsx
const [embeddingProvider, setEmbeddingProvider] = useState(
  settings.embedding_provider ?? "local-fastembed",
);
const [embeddingModel, setEmbeddingModel] = useState(
  settings.embedding_model ?? "intfloat/multilingual-e5-small",
);

const isLocalEmbedding = embeddingProvider === "local-fastembed";
```

Update provider options:

```tsx
const embeddingProviderOptions = useMemo(
  () => Array.from(new Set(["local-fastembed", "openai-compatible", embeddingProvider].filter(Boolean))),
  [embeddingProvider],
);
```

Render local-mode fields conditionally:

```tsx
<label className="grid gap-1 text-sm">
  <span className="text-muted-foreground">{t("settings.embeddingProvider")}</span>
  <select
    className={fieldClassName}
    onChange={(event) => setEmbeddingProvider(event.target.value)}
    value={embeddingProvider}
  >
    <option value="local-fastembed">{t("settings.embeddingProviderLocal")}</option>
    <option value="openai-compatible">{t("settings.embeddingProviderOpenAi")}</option>
  </select>
</label>

<label className="grid gap-1 text-sm">
  <span className="text-muted-foreground">{t("settings.embeddingModelName")}</span>
  <input
    className={fieldClassName}
    onChange={(event) => setEmbeddingModel(event.target.value)}
    type="text"
    value={embeddingModel}
  />
</label>

{isLocalEmbedding ? (
  <p className="text-xs text-muted-foreground">
    {t("settings.embeddingLocalDownloadNotice")}
  </p>
) : (
  <>
    <label className="grid gap-1 text-sm">
      <span className="text-muted-foreground">{t("settings.embeddingBaseUrl")}</span>
      <input
        className={fieldClassName}
        onChange={(event) => setEmbeddingBaseUrl(event.target.value)}
        type="url"
        value={embeddingBaseUrl}
      />
    </label>
    <label className="grid gap-1 text-sm">
      <span className="text-muted-foreground">{t("settings.embeddingApiKey")}</span>
      <input
        className={fieldClassName}
        onChange={(event) => setEmbeddingApiKey(event.target.value)}
        type="password"
        value={embeddingApiKey}
      />
    </label>
  </>
)}
```

Keep save behavior explicit:

```tsx
const input: SaveSettingsInput = {
  chat_provider: chatProvider,
  chat_base_url: chatBaseUrl.trim() || null,
  chat_model: chatModel.trim() || null,
  embedding_provider: embeddingProvider,
  embedding_base_url: isLocalEmbedding ? null : embeddingBaseUrl.trim() || null,
  embedding_model: embeddingModel.trim() || null,
  input_price_per_million: numberOrNull(inputPrice),
  output_price_per_million: numberOrNull(outputPrice),
};

if (!isLocalEmbedding && embeddingApiKey.trim()) {
  input.embedding_api_key = embeddingApiKey.trim();
}
```

Add i18n keys to `frontend/src/i18n/resources.ts`:

```ts
embeddingProviderLocal: "Local model",
embeddingProviderOpenAi: "OpenAI-compatible API",
embeddingModelName: "Embedding model",
embeddingLocalDownloadNotice:
  "First use downloads the local retrieval model and caches it on this machine.",
```

And Simplified Chinese:

```ts
embeddingProviderLocal: "本地模型",
embeddingProviderOpenAi: "兼容 OpenAI 接口",
embeddingModelName: "检索模型",
embeddingLocalDownloadNotice:
  "首次使用会下载本地检索模型，并缓存在当前设备上。",
```

- [ ] **Step 4: Run the frontend tests and verify they pass**

Run:

```bash
npx vitest run src/__tests__/settings-page.test.tsx
npx vitest run src/App.test.tsx
```

Expected: PASS for settings-page and no regression in the main app shell tests.

- [ ] **Step 5: Commit the settings UI update**

```bash
git add frontend/src/components/SettingsPage.tsx frontend/src/__tests__/settings-page.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: add local semantic search settings mode"
```

## Task 5: Verify End-To-End Behavior With Real App Commands

**Files:**
- Modify: none unless verification reveals a bug
- Test: existing Rust and frontend test suites

- [ ] **Step 1: Run the full Rust verification suite**

Run:

```bash
cargo test
```

Expected: PASS for all existing Rust tests plus the new local embedding tests.

- [ ] **Step 2: Run the full frontend verification suite**

Run:

```bash
npx vitest run
npm run build
```

Expected: PASS, with the production build succeeding.

- [ ] **Step 3: Start the app and manually verify real local semantic search setup**

Run:

```bash
npm run tauri dev
```

Manual checks:

1. Open `Settings`.
2. Set chat provider to `openai-compatible`.
3. Set chat base URL to `https://coding.dashscope.aliyuncs.com/v1`.
4. Set chat model to `qwen3.6-plus`.
5. Set semantic search provider to `Local model`.
6. Confirm the default embedding model is `intfloat/multilingual-e5-small`.
7. Save settings.
8. Run `Analyze first Star`.
9. Open `Task Center` and wait for `Build Index` to finish after the first local model download.
10. Run one Chinese query and one English query in `AI 找项目`.

Success criteria:

- first local vector-index task triggers a model download once,
- later vector-index tasks reuse the cached model,
- Chinese and English queries both return semantically plausible repositories,
- no embedding API key is required in local mode.

- [ ] **Step 4: Capture any verification-only cleanup**

If verification exposes a real defect, create a follow-up commit instead of amending prior commits. Keep the fix scoped:

```bash
git add src-tauri/Cargo.toml src-tauri/src/search/mod.rs src-tauri/src/search/fastembed_store.rs src-tauri/src/search/vector_store_factory.rs src-tauri/src/commands.rs src-tauri/src/tasks/runner.rs src-tauri/tests/local_fastembed_store_tests.rs src-tauri/tests/vector_store_factory_tests.rs src-tauri/tests/command_contract_tests.rs frontend/src/components/SettingsPage.tsx frontend/src/__tests__/settings-page.test.tsx frontend/src/i18n/resources.ts
git commit -m "fix: address local embedding verification issue"
```

- [ ] **Step 5: Record the final verification commands in the handoff**

Include this exact checklist in the final implementation summary:

```text
Verified:
- cargo test
- npx vitest run
- npm run build
- manual Tauri verification with local-fastembed + qwen3.6-plus
```
