# Runtime Local Embedding Model Catalog Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the hardcoded local embedding model list with a runtime-editable JSON catalog in app data, while preserving a built-in fallback and the existing Settings install flow.

**Architecture:** Add a backend catalog loader that resolves `app_data/local-embedding-models.json`, creates it from built-in defaults when missing, validates it, and falls back to embedded defaults when invalid. Route all backend “supported local model” decisions through that loader so the frontend remains data-driven and unchanged in architecture.

**Tech Stack:** Rust, Tauri, serde/serde_json, existing app-data path resolution, Vitest, Cargo tests

---

### Task 1: Add Runtime Catalog Loader

**Files:**
- Create: `src-tauri/src/search/local_model_catalog.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Test: `src-tauri/tests/local_model_catalog_tests.rs`

- [ ] **Step 1: Write the failing tests**

```rust
#[tokio::test]
async fn creates_runtime_catalog_from_defaults_when_missing() {
    let app_data_dir = unique_temp_path("catalog-create");

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert!(!catalog.models.is_empty());
    assert!(app_data_dir.join("local-embedding-models.json").exists());
}

#[tokio::test]
async fn uses_runtime_catalog_when_json_is_valid() {
    let app_data_dir = unique_temp_path("catalog-valid");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        r#"{"models":[{"id":"custom/model","label":"Custom Model","recommended":true}]}"#,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert_eq!(catalog.models.len(), 1);
    assert_eq!(catalog.models[0].id, "custom/model");
}

#[tokio::test]
async fn falls_back_to_defaults_when_json_is_invalid() {
    let app_data_dir = unique_temp_path("catalog-invalid");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    std::fs::write(app_data_dir.join("local-embedding-models.json"), b"{not-json").unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert!(catalog
        .models
        .iter()
        .any(|model| model.id == "intfloat/multilingual-e5-small"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_model_catalog_tests -- --nocapture`
Expected: FAIL because `local_model_catalog` module and `load_local_model_catalog` do not exist yet.

- [ ] **Step 3: Write minimal loader implementation**

```rust
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LocalModelCatalogFile {
    pub models: Vec<LocalModelCatalogEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LocalModelCatalogEntry {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub recommended: bool,
}

pub async fn load_local_model_catalog(app_data_dir: &Path) -> AppResult<LocalModelCatalogFile> {
    let catalog_path = app_data_dir.join("local-embedding-models.json");
    if !catalog_path.exists() {
        let defaults = default_local_model_catalog();
        tokio::fs::create_dir_all(app_data_dir).await?;
        tokio::fs::write(&catalog_path, serde_json::to_vec_pretty(&defaults)?).await?;
        return Ok(defaults);
    }

    match tokio::fs::read(&catalog_path).await {
        Ok(bytes) => parse_and_validate_catalog(&bytes).or_else(|_| Ok(default_local_model_catalog())),
        Err(_) => Ok(default_local_model_catalog()),
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_model_catalog_tests -- --nocapture`
Expected: PASS for catalog creation, valid override, and invalid fallback.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/search/local_model_catalog.rs src-tauri/src/search/mod.rs src-tauri/tests/local_model_catalog_tests.rs
git commit -m "feat: add runtime local embedding model catalog loader"
```

### Task 2: Validate and Normalize Catalog Entries

**Files:**
- Modify: `src-tauri/src/search/local_model_catalog.rs`
- Test: `src-tauri/tests/local_model_catalog_tests.rs`

- [ ] **Step 1: Write the failing tests**

```rust
#[tokio::test]
async fn falls_back_to_defaults_when_catalog_has_duplicate_ids() {
    let app_data_dir = unique_temp_path("catalog-duplicate");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        r#"{"models":[
            {"id":"custom/model","label":"One"},
            {"id":" custom/model ","label":"Two"}
        ]}"#,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert!(catalog
        .models
        .iter()
        .any(|model| model.id == "intfloat/multilingual-e5-small"));
}

#[tokio::test]
async fn trims_ids_and_labels_from_valid_catalog_entries() {
    let app_data_dir = unique_temp_path("catalog-trim");
    std::fs::create_dir_all(&app_data_dir).unwrap();
    std::fs::write(
        app_data_dir.join("local-embedding-models.json"),
        r#"{"models":[{"id":" custom/model ","label":" Custom Label ","recommended":true}]}"#,
    )
    .unwrap();

    let catalog = load_local_model_catalog(&app_data_dir).await.unwrap();

    assert_eq!(catalog.models[0].id, "custom/model");
    assert_eq!(catalog.models[0].label, "Custom Label");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_model_catalog_tests -- --nocapture`
Expected: FAIL because the first implementation does not reject duplicates or normalize trimmed fields yet.

- [ ] **Step 3: Add validation and normalization**

```rust
fn validate_catalog(mut catalog: LocalModelCatalogFile) -> AppResult<LocalModelCatalogFile> {
    let mut seen = std::collections::BTreeSet::new();
    for model in &mut catalog.models {
        model.id = model.id.trim().to_string();
        model.label = model.label.trim().to_string();
        if model.id.is_empty() {
            return Err(AppError::Config("local model catalog contains empty model id".to_string()));
        }
        if !seen.insert(model.id.clone()) {
            return Err(AppError::Config(format!(
                "local model catalog contains duplicate model id '{}'",
                model.id
            )));
        }
    }
    Ok(catalog)
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_model_catalog_tests -- --nocapture`
Expected: PASS for duplicate fallback and trim normalization behavior.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/search/local_model_catalog.rs src-tauri/tests/local_model_catalog_tests.rs
git commit -m "feat: validate runtime local embedding model catalog"
```

### Task 3: Replace Hardcoded Supported Model Source

**Files:**
- Modify: `src-tauri/src/search/fastembed_store.rs`
- Modify: `src-tauri/src/search/local_model_manager.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Test: `src-tauri/tests/local_model_manager_tests.rs`
- Test: `src-tauri/tests/local_embedding_commands_tests.rs`
- Test: `src-tauri/tests/vector_store_factory_tests.rs`

- [ ] **Step 1: Write the failing tests**

```rust
#[tokio::test]
async fn local_embedding_models_command_uses_runtime_catalog_entries() {
    let fixture = r#"{"models":[{"id":"custom/model","label":"Custom Model","recommended":true}]}"#;
    let state = seeded_state_with_runtime_catalog(fixture).await;

    let payload = get_local_embedding_models_payload_for_state(&state).await.unwrap();

    assert_eq!(payload.models.len(), 1);
    assert_eq!(payload.models[0].id, "custom/model");
}

#[tokio::test]
async fn delete_local_embedding_model_command_rejects_ids_not_in_runtime_catalog() {
    let fixture = r#"{"models":[{"id":"custom/model","label":"Custom Model","recommended":true}]}"#;
    let state = seeded_state_with_runtime_catalog(fixture).await;

    let error = delete_local_embedding_model_payload_for_state(&state, "BAAI/bge-m3")
        .await
        .unwrap_err();

    assert!(error.to_string().contains("unsupported local embedding model"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_embedding_commands_tests -- --nocapture`
Expected: FAIL because backend still resolves supported models from the built-in static array only.

- [ ] **Step 3: Route supported-model decisions through the catalog loader**

```rust
pub async fn supported_local_models_for_app_data_dir(
    app_data_dir: &Path,
) -> AppResult<Vec<SupportedLocalModel>> {
    let catalog = load_local_model_catalog(app_data_dir).await?;
    Ok(catalog
        .models
        .into_iter()
        .map(|model| SupportedLocalModel {
            id: model.id,
            label: model.label,
            recommended: model.recommended,
        })
        .collect())
}
```

And update callers so they pass `app_data_dir` or a resolved catalog instead of reading `supported_fastembed_models()` directly.

- [ ] **Step 4: Run backend tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_embedding_commands_tests -- --nocapture`
Expected: PASS for runtime-catalog command behavior.

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_model_manager_tests -- --nocapture`
Expected: PASS with runtime-catalog-backed install/delete validation.

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test vector_store_factory_tests -- --nocapture`
Expected: PASS with vector-store gating still depending on installed cache and allowed catalog IDs.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/search/fastembed_store.rs src-tauri/src/search/local_model_manager.rs src-tauri/src/commands.rs src-tauri/src/search/vector_store_factory.rs src-tauri/tests/local_model_manager_tests.rs src-tauri/tests/local_embedding_commands_tests.rs src-tauri/tests/vector_store_factory_tests.rs
git commit -m "feat: drive local embedding model support from runtime catalog"
```

### Task 4: Keep Settings Payload Readiness Compatible with Runtime Catalog

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[tokio::test]
async fn settings_helper_marks_removed_runtime_model_as_not_ready() {
    let db = Db::in_memory().await.unwrap();
    seed_local_fastembed_settings(&db, "removed/model").await;

    let payload = load_settings_payload_with_storage_paths(&db, "app.sqlite", "vectors")
        .await
        .unwrap();

    assert!(!payload.local_embedding_ready);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests settings_helper_marks_removed_runtime_model_as_not_ready -- --nocapture`
Expected: FAIL because readiness logic does not yet consider the runtime catalog source.

- [ ] **Step 3: Update readiness logic**

```rust
let local_embedding_ready = match (embedding_provider, embedding_model) {
    (Some("local-fastembed") | Some("local_fastembed"), Some(model_id))
        if runtime_catalog_models.iter().any(|model| model.id == model_id) =>
    {
        installed_cache_contains_model(model_id)
    }
    _ => false,
};
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests -- --nocapture`
Expected: PASS for payload contract tests and the runtime-catalog readiness case.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: align local embedding readiness with runtime catalog"
```

### Task 5: Verify Frontend Remains Data-Driven

**Files:**
- Modify: `frontend/src/__tests__/settings-page.test.tsx`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write or adjust failing tests**

```tsx
test("renders runtime-provided local embedding model entries", () => {
  renderSettings(
    { embedding_provider: "local-fastembed", embedding_model: "custom/model" },
    "en",
    vi.fn(),
    vi.fn(),
    vi.fn(),
    {
      provider: "local-fastembed",
      selected_model: "custom/model",
      cache_dir: "C:/cache/fastembed-cache",
      models: [
        {
          id: "custom/model",
          label: "Custom Model",
          recommended: true,
          installed: false,
          downloaded_bytes: 0,
          selected: true,
        },
      ],
    },
  );

  expect(screen.getByText("Custom Model")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run tests to verify they fail if assumptions are still hardcoded**

Run: `npm --prefix frontend run test -- src/__tests__/settings-page.test.tsx`
Expected: FAIL if fixtures or assertions still assume the built-in model names only.

- [ ] **Step 3: Keep tests fixture-driven instead of built-in-list-driven**

```tsx
const runtimeCatalogModels = {
  provider: "local-fastembed",
  selected_model: "custom/model",
  cache_dir: "C:/cache/fastembed-cache",
  models: [
    {
      id: "custom/model",
      label: "Custom Model",
      recommended: true,
      installed: false,
      downloaded_bytes: 0,
      selected: true,
    },
  ],
};
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `npm --prefix frontend run test -- src/__tests__/settings-page.test.tsx`
Expected: PASS

Run: `npm --prefix frontend run test -- src/App.test.tsx`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add frontend/src/__tests__/settings-page.test.tsx frontend/src/App.test.tsx
git commit -m "test: make local embedding UI fixtures runtime catalog driven"
```

### Task 6: Final Verification

**Files:**
- Modify: `docs/superpowers/specs/2026-04-25-runtime-local-embedding-model-catalog-design.md` (only if design must be clarified after implementation)

- [ ] **Step 1: Run backend catalog and command regressions**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_model_catalog_tests -- --nocapture`
Expected: PASS

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_embedding_commands_tests -- --nocapture`
Expected: PASS

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test local_model_manager_tests -- --nocapture`
Expected: PASS

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test vector_store_factory_tests -- --nocapture`
Expected: PASS

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests -- --nocapture`
Expected: PASS

- [ ] **Step 2: Run frontend regression**

Run: `npm run frontend:test`
Expected: PASS

- [ ] **Step 3: Record any behavior changes discovered during verification**

```md
- Runtime catalog file auto-creates at `app_data/local-embedding-models.json`
- Invalid catalog now falls back to built-in defaults for that run
- Saved local model IDs not present in the effective catalog remain in settings but report not-ready
```

- [ ] **Step 4: Commit**

```bash
git add .
git commit -m "feat: load local embedding models from runtime catalog"
```

## Self-Review

- Spec coverage: covered runtime file creation, valid override, invalid fallback, duplicate handling, command gating, readiness behavior, and frontend data-driven verification.
- Placeholder scan: no `TODO`, `TBD`, or “implement later” placeholders remain in tasks.
- Type consistency: plan consistently uses `local-embedding-models.json`, `load_local_model_catalog`, `SupportedLocalModel`, `LocalEmbeddingModelsPayload`, and `local_embedding_ready`.
