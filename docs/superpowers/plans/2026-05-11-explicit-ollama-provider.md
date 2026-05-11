# Explicit Ollama Provider Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Ollama a first-class AI chat provider instead of hiding Ollama behavior under OpenAI-compatible settings.

**Architecture:** Backend chat configuration accepts `ollama` and routes only that provider to Ollama native `/api/chat`. OpenAI-compatible remains the generic `/v1/chat/completions` path. Frontend settings expose `Ollama` in the chat provider selector and labels it explicitly.

**Tech Stack:** Rust/Tauri backend, Rig for OpenAI-compatible and Anthropic chat, reqwest for Ollama native chat, React settings UI, Vitest, Cargo tests.

---

### Task 1: Backend Provider Semantics

**Files:**
- Modify: `src-tauri/src/ai/rig_client.rs`
- Modify: `src-tauri/src/ai/mod.rs`
- Test: `src-tauri/tests/ai_parser_tests.rs`

- [x] **Step 1: Write failing backend provider tests**

Add tests proving `ollama` is supported and OpenAI-compatible URLs are not silently remapped:

```rust
#[test]
fn rig_chat_config_accepts_supported_providers() {
    for provider in ["openai", "openai-compatible", "anthropic", "ollama"] {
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
```

- [x] **Step 2: Run backend provider tests and verify they fail**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test rig_chat_config_accepts_supported_providers -- --nocapture
```

Expected: FAIL because `ollama` is not supported yet.

- [x] **Step 3: Implement explicit Ollama provider**

Update validation, URL helper, test chat, and repository analysis so `ollama` is the only provider using native Ollama. Keep OpenAI-compatible on Rig.

- [x] **Step 4: Run backend tests and verify they pass**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test ollama -- --nocapture
```

Expected: PASS for Ollama-specific tests.

### Task 2: Settings UI Provider Option

**Files:**
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `frontend/src/__tests__/settings-page.test.tsx` or existing settings tests if present

- [x] **Step 1: Write failing frontend test**

Add an assertion that the chat provider selector contains `Ollama`.

- [x] **Step 2: Run frontend test and verify it fails**

Run:

```bash
npm --prefix frontend run test -- settings
```

Expected: FAIL because `Ollama` is not present.

- [x] **Step 3: Add `ollama` to settings options and labels**

Update `providerLabel` and `chatProviderOptions` so `Ollama` is visible and translated.

- [x] **Step 4: Run frontend test and verify it passes**

Run:

```bash
npm --prefix frontend run test -- settings
```

Expected: PASS.

### Task 3: Full Verification

**Files:**
- No new source files.

- [x] **Step 1: Format Rust**

Run:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
```

- [x] **Step 2: Run backend tests**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test
```

Expected: all tests pass.

- [x] **Step 3: Run frontend tests and build**

Run:

```bash
npm --prefix frontend run test
npm --prefix frontend run build
```

Expected: all tests pass and build succeeds.

- [x] **Step 4: Check diff hygiene**

Run:

```bash
git diff --check
```

Expected: no whitespace errors; CRLF warnings are acceptable in this repo.
