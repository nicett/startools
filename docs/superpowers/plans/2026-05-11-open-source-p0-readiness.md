# Open Source P0 Readiness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prepare StarTools for an initial public GitHub release by completing P0 legal, metadata, security, documentation, CI, and one runtime consistency fix.

**Architecture:** Keep product architecture unchanged. Add release-facing files at the repository root, CI under `.github/workflows`, and adjust only the narrow runtime readiness and OAuth scope behavior.

**Tech Stack:** Tauri 2, Rust, React, Vite, Vitest, GitHub Actions.

---

### Task 1: Fix Ollama Startup Readiness

**Files:**
- Modify: `src-tauri/src/lib.rs`

- [x] Add a failing unit test showing Ollama chat settings do not need `chat_api_key`.
- [x] Run the targeted test and confirm it fails before the implementation.
- [x] Extract chat readiness so `ollama` requires provider and model only, while remote providers still require API key.
- [x] Run the targeted test and confirm it passes.

### Task 2: Add Legal and Package Metadata

**Files:**
- Create: `LICENSE`
- Modify: `package.json`
- Modify: `src-tauri/Cargo.toml`

- [x] Add MIT license text.
- [x] Set Cargo `license` and `repository`.
- [x] Add root package `name`, `version`, `private`, `license`, and `repository`.

### Task 3: Reduce OAuth Scope

**Files:**
- Modify: `src-tauri/src/github/oauth.rs`
- Modify: `src-tauri/tests/github_oauth_tests.rs`

- [x] Add or update a test requiring the authorize URL to use `read:user user:email`.
- [x] Run the targeted test and confirm scope behavior.
- [x] Change the OAuth scope from `read:user user:email repo` to `read:user user:email`.

### Task 4: Add Open Source Documentation

**Files:**
- Modify: `README.md`
- Modify: `README.zh-CN.md`
- Create: `SECURITY.md`
- Create: `CONTRIBUTING.md`

- [x] Document GitHub OAuth App setup and compile-time environment variables.
- [x] Document Ollama local setup.
- [x] Document verification commands.
- [x] Document security reporting and local credential expectations.
- [x] Document contribution workflow.

### Task 5: Add CI

**Files:**
- Create: `.github/workflows/ci.yml`

- [x] Run frontend install, tests, and build.
- [x] Run Rust clippy and tests.
- [x] Use existing lockfiles and stable toolchains.

### Task 6: Verify and Commit

- [x] Run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`.
- [x] Run `cargo test --manifest-path src-tauri/Cargo.toml`.
- [x] Run `npm --prefix frontend run test`.
- [x] Run `npm --prefix frontend run build`.
- [x] Run `npm --prefix frontend audit --audit-level=moderate`.
- [x] Run `git diff --check`.
- [x] Commit the P0 release readiness changes.
