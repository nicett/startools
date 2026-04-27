# Local Embedding Installer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a first-run local embedding model installer so users can choose, install, monitor, and remove FastEmbed models from Settings instead of relying on hidden on-demand downloads.

**Architecture:** Keep `local-fastembed` as the local semantic-search provider, but move model visibility and lifecycle into explicit app commands and Settings UI. The backend will expose a small local-model management API layered on top of the existing FastEmbed cache directory, while the frontend will replace the freeform local model field with a managed model list and installation actions. Runtime consumers such as AI Finder and repository vector indexing will read the same model status and degrade cleanly when a selected local model is not installed.

**Tech Stack:** React 19 + Vitest, Tauri 2 commands, Rust async backend, `fastembed`, LanceDB

---

## File Structure

**Modify**

- `frontend/src/types.ts`
  Add local embedding model status payload types used by the Settings screen and runtime gating.
- `frontend/src/lib/api.ts`
  Add Tauri invoke wrappers for local embedding model status, install, and delete commands.
- `frontend/src/components/SettingsPage.tsx`
  Replace the freeform local embedding text field path with a managed installer panel and local model actions.
- `frontend/src/App.tsx`
  Load installer state, pass it into `SettingsPage`, and refresh it after save/install/delete actions.
- `frontend/src/i18n/resources.ts`
  Add copy for model cards, install/delete buttons, progress/error messages, and “not installed” fallback states.
- `frontend/src/__tests__/settings-page.test.tsx`
  Cover the new installer panel, disabled states, and save behavior.
- `frontend/src/App.test.tsx`
  Cover Settings-driven installation flow and runtime fallback messaging wiring.
- `frontend/src/components/AiFinderPanel.tsx`
  Show an explicit local-model-not-installed state instead of silently implying semantic search is ready.
- `src-tauri/src/commands.rs`
  Add payload structs and Tauri commands for listing local model status, installing, deleting, and resolving readiness.
- `src-tauri/src/search/fastembed_store.rs`
  Add reusable model metadata, cache-path helpers, installation probing, explicit prefetch/install, and delete helpers.
- `src-tauri/src/search/vector_store_factory.rs`
  Refuse local vector-store construction unless the selected model is both supported and installed.
- `src-tauri/src/tasks/runner.rs`
  Keep task execution from attempting vector indexing when the local model is absent; preserve clean failure messages.

**Create**

- `src-tauri/src/search/local_model_manager.rs`
  Backend service layer for supported local models, cache inspection, install/delete operations, and payload mapping.
- `src-tauri/tests/local_model_manager_tests.rs`
  Unit tests for status detection, cache-path resolution, install/delete semantics, and supported-model payloads.
- `src-tauri/tests/local_embedding_commands_tests.rs`
  Contract tests for the new Tauri command payloads.

**Existing references**

- `src-tauri/src/search/mod.rs`
  Export the new local model manager module.
- `src-tauri/tests/local_fastembed_store_tests.rs`
  Extend current model-list expectations and supported-model invariants.

---

### Task 1: Define local embedding model metadata and status payloads

**Files:**
- Modify: `src-tauri/src/search/fastembed_store.rs`
- Create: `src-tauri/src/search/local_model_manager.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Create: `src-tauri/tests/local_model_manager_tests.rs`

- [ ] **Step 1: Write the failing tests for supported model metadata and install-state probing**

```rust
use startools_lib::search::local_model_manager::{
    local_model_statuses_for_cache_dir, supported_local_models,
};

#[test]
fn supported_local_models_expose_expected_defaults() {
    let models = supported_local_models();

    assert_eq!(models[0].id, "intfloat/multilingual-e5-small");
    assert!(models.iter().any(|model| model.id == "BAAI/bge-m3"));
    assert!(models.iter().all(|model| !model.label.trim().is_empty()));
}

#[test]
fn cache_probe_marks_missing_models_as_not_installed() {
    let temp = tempfile::tempdir().unwrap();
    let statuses = local_model_statuses_for_cache_dir(temp.path()).unwrap();

    assert!(statuses.iter().all(|status| !status.installed));
    assert!(statuses.iter().all(|status| status.downloaded_bytes == 0));
}
```

- [ ] **Step 2: Run the new Rust tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml local_model_manager_tests -- --nocapture`

Expected: FAIL because `local_model_manager` and its exported functions do not exist yet.

- [ ] **Step 3: Add focused model metadata and cache inspection helpers**

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportedLocalModel {
    pub id: &'static str,
    pub label: &'static str,
    pub recommended: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalModelInstallStatus {
    pub id: String,
    pub installed: bool,
    pub downloaded_bytes: u64,
}

pub fn supported_local_models() -> Vec<SupportedLocalModel> {
    vec![
        SupportedLocalModel {
            id: "intfloat/multilingual-e5-small",
            label: "Multilingual E5 Small",
            recommended: true,
        },
        SupportedLocalModel {
            id: "intfloat/multilingual-e5-base",
            label: "Multilingual E5 Base",
            recommended: false,
        },
        SupportedLocalModel {
            id: "BAAI/bge-m3",
            label: "BGE M3",
            recommended: false,
        },
        SupportedLocalModel {
            id: "Alibaba-NLP/gte-base-en-v1.5",
            label: "GTE Base EN v1.5",
            recommended: false,
        },
    ]
}
```

- [ ] **Step 4: Implement install-state probing using the existing FastEmbed cache directory**

```rust
pub fn local_model_statuses_for_cache_dir(
    cache_dir: &std::path::Path,
) -> crate::error::AppResult<Vec<LocalModelInstallStatus>> {
    supported_local_models()
        .into_iter()
        .map(|model| {
            let model_dir = cache_dir.join(model.id.replace('/', "--"));
            let downloaded_bytes = dir_size_bytes(&model_dir)?;
            Ok(LocalModelInstallStatus {
                id: model.id.to_string(),
                installed: downloaded_bytes > 0,
                downloaded_bytes,
            })
        })
        .collect()
}
```

- [ ] **Step 5: Export the new manager module**

```rust
pub mod local_model_manager;
```

- [ ] **Step 6: Re-run the targeted Rust tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml local_model_manager_tests -- --nocapture`

Expected: PASS

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/search/fastembed_store.rs src-tauri/src/search/local_model_manager.rs src-tauri/src/search/mod.rs src-tauri/tests/local_model_manager_tests.rs
git commit -m "feat: add local embedding model metadata"
```

### Task 2: Add explicit install and delete operations for local FastEmbed models

**Files:**
- Modify: `src-tauri/src/search/fastembed_store.rs`
- Modify: `src-tauri/src/search/local_model_manager.rs`
- Create: `src-tauri/tests/local_model_manager_tests.rs`

- [ ] **Step 1: Write the failing tests for explicit install and delete operations**

```rust
#[tokio::test]
async fn install_local_model_prefetches_into_cache_dir() {
    let temp = tempfile::tempdir().unwrap();

    startools_lib::search::local_model_manager::install_local_model_for_tests(
        "intfloat/multilingual-e5-small",
        temp.path(),
    )
    .await
    .unwrap();

    let statuses =
        startools_lib::search::local_model_manager::local_model_statuses_for_cache_dir(temp.path())
            .unwrap();
    assert!(statuses.iter().any(|item| item.id == "intfloat/multilingual-e5-small" && item.installed));
}

#[tokio::test]
async fn delete_local_model_removes_cached_files() {
    let temp = tempfile::tempdir().unwrap();
    startools_lib::search::local_model_manager::seed_model_cache_for_tests(
        "intfloat/multilingual-e5-small",
        temp.path(),
    )
    .unwrap();

    startools_lib::search::local_model_manager::delete_local_model_cache_for_tests(
        "intfloat/multilingual-e5-small",
        temp.path(),
    )
    .unwrap();

    let statuses =
        startools_lib::search::local_model_manager::local_model_statuses_for_cache_dir(temp.path())
            .unwrap();
    assert!(statuses.iter().any(|item| item.id == "intfloat/multilingual-e5-small" && !item.installed));
}
```

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml local_model_manager_tests -- --nocapture`

Expected: FAIL because install/delete helpers do not exist yet.

- [ ] **Step 3: Add a reusable explicit FastEmbed prefetch helper**

```rust
pub fn model_cache_dir(cache_dir: &std::path::Path, model_id: &str) -> std::path::PathBuf {
    cache_dir.join(model_id.replace('/', "--"))
}

pub fn install_fastembed_model(
    model_name: &str,
    cache_dir: std::path::PathBuf,
) -> crate::error::AppResult<()> {
    let model = resolve_fastembed_model(model_name)?;
    let options = TextInitOptions::new(model)
        .with_cache_dir(cache_dir)
        .with_show_download_progress(false);

    let _ = TextEmbedding::try_new(options).map_err(|err| {
        crate::error::AppError::Search(format!(
            "initialize local fastembed model '{model_name}': {err}"
        ))
    })?;

    Ok(())
}
```

- [ ] **Step 4: Add delete helpers in the manager layer**

```rust
pub fn delete_local_model_cache(model_id: &str, cache_dir: &std::path::Path) -> AppResult<()> {
    let dir = model_cache_dir(cache_dir, model_id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|err| AppError::Search(format!("remove model cache '{}': {err}", dir.display())))?;
    }
    Ok(())
}
```

- [ ] **Step 5: Re-run the tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml local_model_manager_tests -- --nocapture`

Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/search/fastembed_store.rs src-tauri/src/search/local_model_manager.rs src-tauri/tests/local_model_manager_tests.rs
git commit -m "feat: add explicit local model install commands"
```

### Task 3: Expose local model management through Tauri commands

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Create: `src-tauri/tests/local_embedding_commands_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing command-contract tests**

```rust
#[tokio::test]
async fn local_embedding_models_command_returns_supported_models() {
    let payload = startools_lib::commands::get_local_embedding_models_payload_for_tests("C:/tmp/cache")
        .await
        .unwrap();

    assert!(payload.models.iter().any(|model| model.id == "intfloat/multilingual-e5-small"));
}

#[tokio::test]
async fn install_local_embedding_model_command_rejects_unknown_model() {
    let err = startools_lib::commands::install_local_embedding_model_payload_for_tests(
        "not-a-real-model",
        "C:/tmp/cache",
    )
    .await
    .unwrap_err();

    assert!(err.to_string().contains("unsupported local embedding model"));
}
```

- [ ] **Step 2: Run the command tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml local_embedding_commands_tests -- --nocapture`

Expected: FAIL because command payloads do not exist.

- [ ] **Step 3: Add serializable payload structs and payload helpers**

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalEmbeddingModelPayload {
    pub id: String,
    pub label: String,
    pub recommended: bool,
    pub installed: bool,
    pub downloaded_bytes: u64,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalEmbeddingModelsPayload {
    pub provider: String,
    pub selected_model: Option<String>,
    pub cache_dir: String,
    pub models: Vec<LocalEmbeddingModelPayload>,
}
```

- [ ] **Step 4: Add commands for list/install/delete**

```rust
#[tauri::command]
pub async fn get_local_embedding_models(
    state: State<'_, AppState>,
) -> Result<LocalEmbeddingModelsPayload, CommandError> { /* ... */ }

#[tauri::command]
pub async fn install_local_embedding_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelsPayload, CommandError> { /* ... */ }

#[tauri::command]
pub async fn delete_local_embedding_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelsPayload, CommandError> { /* ... */ }
```

- [ ] **Step 5: Register the new commands in the Tauri invoke surface and extend contract assertions**

```rust
assert!(json["models"].is_array());
assert_eq!(json["provider"], "local-fastembed");
```

- [ ] **Step 6: Re-run the command tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml local_embedding_commands_tests command_contract_tests -- --nocapture`

Expected: PASS

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/tests/local_embedding_commands_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: expose local embedding model management commands"
```

### Task 4: Gate local vector-store creation on installed-model readiness

**Files:**
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/tests/vector_store_factory_tests.rs`

- [ ] **Step 1: Write a failing vector-store test for uninstalled local models**

```rust
#[tokio::test]
async fn local_fastembed_requires_installed_cache_before_factory_returns_store() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        ..default_settings()
    };

    let vector_store = build_vector_store_from_settings(
        Some(&settings),
        temp_vector_db_path().to_str().unwrap(),
    )
    .await
    .unwrap();

    assert!(vector_store.is_none());
}
```

- [ ] **Step 2: Run the targeted factory test and verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml vector_store_factory_tests -- --nocapture`

Expected: FAIL because the factory currently constructs local FastEmbed stores even when nothing is preinstalled.

- [ ] **Step 3: Add an installed-model check before constructing the local vector store**

```rust
if recognize_local_embedding_provider(provider).is_some() {
    if !is_supported_fastembed_model(model) {
        return Ok(None);
    }

    let cache_dir = fastembed_cache_dir_for_db_path(vector_db_path);
    if !is_fastembed_model_installed(model, &cache_dir)? {
        return Ok(None);
    }

    return Ok(Some(Arc::new(FastEmbedVectorStore::new(
        vector_db_path.to_string(),
        VectorStoreConfig { /* ... */ },
    )?)));
}
```

- [ ] **Step 4: Preserve clean task-worker behavior when the vector store is absent**

```rust
let vector_store =
    configured_vector_store(settings.as_ref(), &account.vector_db_path).await?;
let supported_kinds =
    supported_repository_task_kinds(analyzer.is_some(), vector_store.is_some());
```

This step should not change behavior shape; it should verify the worker continues to skip vector tasks when the local model is not installed instead of crashing.

- [ ] **Step 5: Re-run the targeted tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml vector_store_factory_tests task_runner_tests -- --nocapture`

Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/search/vector_store_factory.rs src-tauri/src/tasks/runner.rs src-tauri/tests/vector_store_factory_tests.rs
git commit -m "feat: require installed local model before vector search"
```

### Task 5: Add frontend payload types and API wrappers for installer workflows

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write failing frontend tests for installer API wiring**

```tsx
it("loads local embedding model statuses for settings", async () => {
  apiMocks.getLocalEmbeddingModels.mockResolvedValue({
    provider: "local-fastembed",
    selected_model: "intfloat/multilingual-e5-small",
    cache_dir: "C:/cache",
    models: [
      {
        id: "intfloat/multilingual-e5-small",
        label: "Multilingual E5 Small",
        recommended: true,
        installed: false,
        downloaded_bytes: 0,
        selected: true,
      },
    ],
  });

  render(<App />);
  await user.click(screen.getByRole("button", { name: "Settings" }));

  expect(await screen.findByText("Multilingual E5 Small")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the frontend test and verify it fails**

Run: `npm --prefix frontend run test -- src/App.test.tsx`

Expected: FAIL because the API wrapper and payload types do not exist.

- [ ] **Step 3: Add payload types**

```ts
export interface LocalEmbeddingModel {
  id: string;
  label: string;
  recommended: boolean;
  installed: boolean;
  downloaded_bytes: number;
  selected: boolean;
}

export interface LocalEmbeddingModelsPayload {
  provider: string;
  selected_model: string | null;
  cache_dir: string;
  models: LocalEmbeddingModel[];
}
```

- [ ] **Step 4: Add invoke wrappers**

```ts
export function getLocalEmbeddingModels(): Promise<LocalEmbeddingModelsPayload> {
  return invoke<LocalEmbeddingModelsPayload>("get_local_embedding_models");
}

export function installLocalEmbeddingModel(modelId: string): Promise<LocalEmbeddingModelsPayload> {
  return invoke<LocalEmbeddingModelsPayload>("install_local_embedding_model", { modelId });
}

export function deleteLocalEmbeddingModel(modelId: string): Promise<LocalEmbeddingModelsPayload> {
  return invoke<LocalEmbeddingModelsPayload>("delete_local_embedding_model", { modelId });
}
```

- [ ] **Step 5: Re-run the targeted frontend test**

Run: `npm --prefix frontend run test -- src/App.test.tsx`

Expected: PASS or advance to the next UI failure inside `App`.

- [ ] **Step 6: Commit**

```bash
git add frontend/src/types.ts frontend/src/lib/api.ts frontend/src/App.test.tsx
git commit -m "feat: add frontend local model api bindings"
```

### Task 6: Replace the local embedding text field with a managed installer panel

**Files:**
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write failing SettingsPage tests for the installer panel**

```tsx
test("shows install buttons for uninstalled local models", async () => {
  renderSettings(
    { embedding_provider: "local-fastembed", embedding_model: "intfloat/multilingual-e5-small" },
    "en",
    vi.fn(),
    vi.fn(),
    vi.fn(),
    {
      provider: "local-fastembed",
      selected_model: "intfloat/multilingual-e5-small",
      cache_dir: "C:/cache",
      models: [
        {
          id: "intfloat/multilingual-e5-small",
          label: "Multilingual E5 Small",
          recommended: true,
          installed: false,
          downloaded_bytes: 0,
          selected: true,
        },
      ],
    },
  );

  expect(screen.getByRole("button", { name: /Install model/i })).toBeInTheDocument();
  expect(screen.queryByRole("textbox", { name: /Embedding model/i })).not.toBeInTheDocument();
});
```

- [ ] **Step 2: Run the SettingsPage tests and verify they fail**

Run: `npm --prefix frontend run test -- src/__tests__/settings-page.test.tsx`

Expected: FAIL because `SettingsPage` still renders a freeform local model textbox.

- [ ] **Step 3: Add installer props and render local model cards**

```tsx
interface SettingsPageProps {
  localEmbeddingModels?: LocalEmbeddingModelsPayload | null;
  isInstallingLocalEmbeddingModel?: boolean;
  onInstallLocalEmbeddingModel?: (modelId: string) => void | Promise<void>;
  onDeleteLocalEmbeddingModel?: (modelId: string) => void | Promise<void>;
}
```

```tsx
{embeddingIsLocal ? (
  <div className="grid gap-3">
    {localEmbeddingModels?.models.map((model) => (
      <article key={model.id} className="rounded-md border p-3">
        <div className="flex items-center justify-between gap-3">
          <div>
            <p className="font-medium">{model.label}</p>
            <p className="text-xs text-muted-foreground">{model.id}</p>
          </div>
          {model.installed ? (
            <button type="button" onClick={() => onDeleteLocalEmbeddingModel?.(model.id)}>
              {t("settings.deleteLocalEmbeddingModel")}
            </button>
          ) : (
            <button type="button" onClick={() => onInstallLocalEmbeddingModel?.(model.id)}>
              {t("settings.installLocalEmbeddingModel")}
            </button>
          )}
        </div>
      </article>
    ))}
  </div>
) : null}
```

- [ ] **Step 4: Save the selected local model from the selected card instead of a textbox**

```tsx
const embeddingModelValue = embeddingIsLocal
  ? localEmbeddingModels?.selected_model ?? DEFAULT_LOCAL_EMBEDDING_MODEL
  : embeddingRemoteModel.trim();
```

- [ ] **Step 5: Add i18n strings for installer copy**

```ts
installLocalEmbeddingModel: "Install model",
deleteLocalEmbeddingModel: "Delete local cache",
localEmbeddingInstalled: "Installed",
localEmbeddingNotInstalled: "Not installed",
localEmbeddingRecommended: "Recommended",
localEmbeddingCacheLocation: "Local model cache",
```

- [ ] **Step 6: Re-run the SettingsPage tests**

Run: `npm --prefix frontend run test -- src/__tests__/settings-page.test.tsx`

Expected: PASS

- [ ] **Step 7: Commit**

```bash
git add frontend/src/components/SettingsPage.tsx frontend/src/__tests__/settings-page.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: add settings local model installer panel"
```

### Task 7: Wire installer state and actions through App

**Files:**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write failing App tests for loading and refreshing model state**

```tsx
it("refreshes local model statuses after installing a model", async () => {
  apiMocks.getLocalEmbeddingModels
    .mockResolvedValueOnce(initialModels)
    .mockResolvedValueOnce(installedModels);
  apiMocks.installLocalEmbeddingModel.mockResolvedValue(installedModels);

  render(<App />);
  await user.click(screen.getByRole("button", { name: "Settings" }));
  await user.click(await screen.findByRole("button", { name: "Install model" }));

  await waitFor(() => expect(apiMocks.installLocalEmbeddingModel).toHaveBeenCalledWith("intfloat/multilingual-e5-small"));
  expect(await screen.findByText("Installed")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the App tests and verify they fail**

Run: `npm --prefix frontend run test -- src/App.test.tsx`

Expected: FAIL because `App` does not load or pass local model state.

- [ ] **Step 3: Add `localEmbeddingModels` and installer loading state to `App`**

```tsx
const [localEmbeddingModels, setLocalEmbeddingModels] =
  useState<LocalEmbeddingModelsPayload | null>(null);
const [isInstallingLocalEmbeddingModel, setIsInstallingLocalEmbeddingModel] = useState(false);
```

- [ ] **Step 4: Load model status whenever Tauri is available and Settings is opened**

```tsx
useEffect(() => {
  if (!tauriRuntime || activeView !== "settings") {
    return;
  }

  void getLocalEmbeddingModels()
    .then(setLocalEmbeddingModels)
    .catch((error) => setStatusMessage(getErrorMessage(error)));
}, [activeView, tauriRuntime]);
```

- [ ] **Step 5: Add install/delete handlers and refresh after save/install/delete**

```tsx
async function handleInstallLocalEmbeddingModel(modelId: string) {
  setIsInstallingLocalEmbeddingModel(true);
  try {
    const payload = await installLocalEmbeddingModel(modelId);
    setLocalEmbeddingModels(payload);
  } finally {
    setIsInstallingLocalEmbeddingModel(false);
  }
}
```

- [ ] **Step 6: Pass the new props into `SettingsPageWithAccountActions`**

```tsx
<SettingsPageWithAccountActions
  localEmbeddingModels={localEmbeddingModels}
  isInstallingLocalEmbeddingModel={isInstallingLocalEmbeddingModel}
  onInstallLocalEmbeddingModel={handleInstallLocalEmbeddingModel}
  onDeleteLocalEmbeddingModel={handleDeleteLocalEmbeddingModel}
  /* existing props */
/>
```

- [ ] **Step 7: Re-run the App tests**

Run: `npm --prefix frontend run test -- src/App.test.tsx`

Expected: PASS

- [ ] **Step 8: Commit**

```bash
git add frontend/src/App.tsx frontend/src/App.test.tsx
git commit -m "feat: wire local model installer state through app"
```

### Task 8: Degrade AI Finder and vector features cleanly when a local model is selected but not installed

**Files:**
- Modify: `frontend/src/components/AiFinderPanel.tsx`
- Modify: `frontend/src/__tests__/ai-finder.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `src-tauri/src/commands.rs`

- [ ] **Step 1: Write failing tests for the uninstalled-local-model fallback**

```tsx
test("shows install guidance when local semantic search is selected but not installed", () => {
  render(
    <AiFinderPanel
      embeddingConfigured={false}
      localEmbeddingReady={false}
      isRuntimeAvailable
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
      repositoryCount={10}
    />
  );

  expect(screen.getByText(/install a local embedding model in Settings/i)).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the AI Finder tests and verify they fail**

Run: `npm --prefix frontend run test -- src/__tests__/ai-finder.test.tsx`

Expected: FAIL because the panel has no explicit local-model readiness prop or message.

- [ ] **Step 3: Extend runtime settings payload with local-model readiness**

```rust
pub struct SettingsPayload {
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub embedding_configured: bool,
    pub local_embedding_ready: bool,
    /* existing fields */
}
```

- [ ] **Step 4: Use `local_embedding_ready` to drive UI fallback messaging**

```tsx
const effectiveSearchMode =
  searchMode ?? (embeddingConfigured && localEmbeddingReady ? "semantic" : "basic");
```

```tsx
{!localEmbeddingReady ? (
  <p>{t("home.aiFinder.installLocalEmbeddingModel")}</p>
) : null}
```

- [ ] **Step 5: Re-run the AI Finder and settings contract tests**

Run: `npm --prefix frontend run test -- src/__tests__/ai-finder.test.tsx && cargo test --manifest-path src-tauri/Cargo.toml command_contract_tests -- --nocapture`

Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add frontend/src/components/AiFinderPanel.tsx frontend/src/__tests__/ai-finder.test.tsx frontend/src/i18n/resources.ts src-tauri/src/commands.rs
git commit -m "feat: add uninstalled local model fallback states"
```

### Task 9: Full verification and cleanup

**Files:**
- Modify as needed based on failures from the full suites above.

- [ ] **Step 1: Run frontend tests**

Run: `npm run frontend:test`

Expected: PASS

- [ ] **Step 2: Run targeted Rust suites covering the new flow**

Run: `cargo test --manifest-path src-tauri/Cargo.toml local_model_manager_tests local_embedding_commands_tests local_fastembed_store_tests vector_store_factory_tests command_contract_tests -- --nocapture`

Expected: PASS

- [ ] **Step 3: Run the full Rust test suite if the targeted suites pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture`

Expected: PASS

- [ ] **Step 4: Manual verification in the desktop app**

Run:

```bash
npm run dev
```

Verify:
- Settings shows all supported local models.
- Installing `intfloat/multilingual-e5-small` changes status from “Not installed” to “Installed”.
- Deleting a non-selected installed model removes its local cache.
- AI Finder shows install guidance when local provider is selected but no model is installed.
- After installation, semantic search resumes without requiring a hidden download.

- [ ] **Step 5: Commit**

```bash
git add frontend src-tauri
git commit -m "feat: add local embedding installer workflow"
```

## Self-Review

- Spec coverage: covered managed model list, install/delete commands, runtime gating, Settings UX, and AI Finder fallback behavior.
- Placeholder scan: no `TODO`, `TBD`, or “appropriate handling” placeholders remain.
- Type consistency: the plan consistently uses `LocalEmbeddingModelsPayload`, `LocalEmbeddingModel`, `local_embedding_ready`, and `local-fastembed`.
