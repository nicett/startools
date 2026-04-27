# Local Embedding Selector And Install Root Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make local embedding model selection install-first and dropdown-based, while moving local embedding catalog/cache files under `./startools-data`.

**Architecture:** Add a backend runtime-root helper for local embedding files, route catalog/cache/status/install/readiness/vector-store logic through it, then replace the Settings model-card UI with a single dropdown workflow. Keep account databases and vector DBs in their existing account-scoped locations.

**Tech Stack:** Rust, Tauri, serde, tokio, React, TypeScript, Vitest, Cargo tests

---

### Task 1: Add Local Embedding Runtime Root Helper

**Files:**
- Create: `src-tauri/src/search/local_embedding_runtime.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Test: `src-tauri/tests/local_embedding_runtime_tests.rs`

- [ ] Add helper functions:
  - `local_embedding_data_dir() -> AppResult<PathBuf>`
  - `local_embedding_catalog_path() -> AppResult<PathBuf>`
  - `local_embedding_cache_dir() -> AppResult<PathBuf>`
  - `local_embedding_data_dir_from_root(root: &Path) -> PathBuf`
- [ ] Use executable parent as the install-root anchor, with `STARTOOLS_LOCAL_EMBEDDING_ROOT` as a test/dev override.
- [ ] Test that an override root resolves to `<root>/startools-data`, catalog resolves to `<root>/startools-data/local-embedding-models.json`, and cache resolves to `<root>/startools-data/fastembed-cache`.

### Task 2: Move Catalog And Cache Callers To Runtime Root

**Files:**
- Modify: `src-tauri/src/search/local_model_catalog.rs`
- Modify: `src-tauri/src/search/local_model_manager.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Test: `src-tauri/tests/local_model_catalog_tests.rs`
- Test: `src-tauri/tests/local_model_manager_tests.rs`
- Test: `src-tauri/tests/local_embedding_commands_tests.rs`
- Test: `src-tauri/tests/vector_store_factory_tests.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] Keep low-level functions that accept explicit dirs for tests.
- [ ] Add command-facing helpers that resolve `startools-data` internally.
- [ ] Change `get_local_embedding_models`, install, delete, `local_embedding_ready`, and local vector-store creation to use shared runtime cache.
- [ ] Preserve catalog validation, fallback, and generated default JSON behavior.

### Task 3: Enforce Installed-Only Local Save

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/local_embedding_commands_tests.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] Add backend validation for local embedding settings saves.
- [ ] Reject local provider saves when `embedding_model` is not present and installed in the effective catalog.
- [ ] Preserve remote provider save behavior.
- [ ] Add tests for saving an uninstalled local model and saving an installed local model.

### Task 4: Replace Settings Model Cards With Dropdown Workflow

**Files:**
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] Render one local model dropdown in local embedding mode.
- [ ] Label options with installed state.
- [ ] Install button targets the currently selected uninstalled dropdown model.
- [ ] Delete button targets the currently selected installed dropdown model.
- [ ] Block local-mode save when the selected model is uninstalled.
- [ ] Move Account & Storage section to the bottom of the page.

### Task 5: Update App Integration Tests And Final Verification

**Files:**
- Modify: `frontend/src/App.test.tsx`

- [ ] Update App tests for dropdown-based local model behavior.
- [ ] Run targeted backend tests:
  - `cargo test --manifest-path src-tauri/Cargo.toml --test local_embedding_runtime_tests --test local_model_catalog_tests --test local_model_manager_tests --test local_embedding_commands_tests --test vector_store_factory_tests --test command_contract_tests -- --nocapture`
- [ ] Run targeted frontend tests:
  - `npm run frontend:test -- App.test.tsx settings-page.test.tsx`
- [ ] Run broader frontend tests if targeted tests pass:
  - `npm run frontend:test`
