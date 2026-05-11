# Release Packaging P1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Windows installer packaging and tag-driven GitHub Release automation for StarTools.

**Architecture:** Configure Tauri to build one Windows NSIS installer target and add a separate release workflow that builds and uploads artifacts on `v*` tags. Keep signing and updater support out of scope for this pass.

**Tech Stack:** Tauri 2, GitHub Actions, Windows NSIS bundle, npm, Rust.

---

### Task 1: Configure Tauri Bundling

**Files:**
- Modify: `src-tauri/tauri.conf.json`

- [x] Enable `bundle.active`.
- [x] Set `bundle.targets` to `["nsis"]`.
- [x] Add publisher, homepage, copyright, license, license file, category, and Windows NSIS current-user installer settings.

### Task 2: Add Release Workflow

**Files:**
- Create: `.github/workflows/release.yml`

- [x] Trigger on `v*` tags.
- [x] Install frontend dependencies.
- [x] Build the Tauri app.
- [x] Upload `src-tauri/target/release/bundle/nsis/*` as workflow artifacts.
- [x] Publish those artifacts to a GitHub Release.

### Task 3: Document Release Flow

**Files:**
- Modify: `README.md`
- Modify: `README.zh-CN.md`

- [x] Document local packaging with `npm run build`.
- [x] Document `v0.1.0`-style tag release trigger.
- [x] Document optional `STARTOOLS_GITHUB_CLIENT_ID` and `STARTOOLS_GITHUB_CLIENT_SECRET` release secrets.

### Task 4: Verify and Commit

- [x] Run `npm run build`.
- [x] Run `git diff --check`.
- [x] Commit release packaging changes.
