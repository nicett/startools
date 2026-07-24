# Open Source Publication Readiness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete the repository-level governance, documentation, privacy, and supply-chain checks required before publishing the existing StarTools project on GitHub.

**Architecture:** Keep runtime code unchanged. Treat `scripts/e2e-smoke.mjs` as the repository contract test, add GitHub-native governance and maintenance configuration under `.github`, enforce Rust dependency license/source policy through `cargo-deny`, and align release-facing Markdown with the existing cross-platform release workflow.

**Tech Stack:** Markdown, GitHub Actions, Dependabot, gitleaks, cargo-deny, Node.js repository smoke checks.

---

### Task 1: Add a Failing Open Source Repository Contract

**Files:**
- Modify: `scripts/e2e-smoke.mjs`

- [ ] Add these paths to the required file list:

```js
"CHANGELOG.md",
"CODE_OF_CONDUCT.md",
"THIRD_PARTY_NOTICES.md",
".github/PULL_REQUEST_TEMPLATE.md",
".github/ISSUE_TEMPLATE/bug_report.yml",
".github/ISSUE_TEMPLATE/feature_request.yml",
".github/ISSUE_TEMPLATE/config.yml",
".github/dependabot.yml",
"deny.toml",
```

- [ ] Require CI to contain `gitleaks/gitleaks-action` and `EmbarkStudios/cargo-deny-action`.
- [ ] Require `SECURITY.md` to contain the private advisory URL and response timeline.
- [ ] Run `npm run smoke` and confirm it fails on the missing files.

### Task 2: Add Community Governance Files

**Files:**
- Create: `CODE_OF_CONDUCT.md`
- Create: `.github/PULL_REQUEST_TEMPLATE.md`
- Create: `.github/ISSUE_TEMPLATE/bug_report.yml`
- Create: `.github/ISSUE_TEMPLATE/feature_request.yml`
- Create: `.github/ISSUE_TEMPLATE/config.yml`
- Create: `.github/dependabot.yml`

- [ ] Add a concise conduct policy covering respectful participation, unacceptable behavior,
  scope, enforcement, and private reporting through repository security advisories.
- [ ] Add a pull request checklist for focused scope, tests, secret review, documentation, and
  breaking changes.
- [ ] Add YAML issue forms that collect reproduction/version/platform details and route security
  reports away from public issues.
- [ ] Configure weekly Dependabot updates for npm in `/frontend`, Cargo in `/src-tauri`, and
  GitHub Actions in `/`, each with a bounded open-PR limit.
- [ ] Run `npm run smoke`; expected failure moves to the still-missing policy and documentation
  files.

### Task 3: Add Supply-Chain Policy

**Files:**
- Create: `deny.toml`
- Create: `THIRD_PARTY_NOTICES.md`
- Modify: `.github/workflows/ci.yml`

- [ ] Add a `deny.toml` license allow list for permissive and weak-copyleft licenses actually used
  by the dependency graph, set confidence threshold to `0.8`, and allow only crates.io sources.
- [ ] Run:

```powershell
cargo deny --manifest-path src-tauri/Cargo.toml check licenses sources
```

  Expected: initially fail if a dependency license needs a narrow exception; add only documented,
  crate-specific exceptions and rerun until it passes.
- [ ] Add `EmbarkStudios/cargo-deny-action@v2` to CI with `command: check licenses sources` and
  `manifest-path: src-tauri/Cargo.toml`.
- [ ] Add `gitleaks/gitleaks-action@v2` after checkout with `fetch-depth: 0` and `GITHUB_TOKEN`.
- [ ] Document that dependency license metadata is enforced by `cargo-deny`, while bundled runtime
  components remain governed by their upstream license files.

### Task 4: Align Public Documentation

**Files:**
- Modify: `README.md`
- Modify: `README.zh-CN.md`
- Modify: `CONTRIBUTING.md`
- Modify: `SECURITY.md`
- Create: `CHANGELOG.md`

- [ ] Update README features and build sections to describe Windows NSIS, macOS DMG, Linux DEB and
  AppImage, Chromium workflow tests, and the release signing guide.
- [ ] Apply equivalent release-facing changes to the Chinese README.
- [ ] Update contributor verification commands to include build, Chromium E2E, smoke, npm audit,
  cargo audit, cargo-deny, fmt, Clippy, Rust tests, and `git diff --check`.
- [ ] Update the maintainer release section with the three-platform artifact flow and the exact
  Windows/macOS signing secret names documented in `docs/release/signing.md`.
- [ ] Add a security response target of seven days for acknowledgement and direct reporters to
  `https://github.com/nicett/startools/security/advisories/new`.
- [ ] Add a Keep a Changelog-style `0.1.0` entry summarizing the initial public release without
  inventing an unpublished release date.

### Task 5: Remove Personal Local Paths

**Files:**
- Modify: `docs/superpowers/specs/2026-04-24-account-isolation-b-phase-design.md`

- [ ] Replace `C:\Users\developer\AppData\Local\...` examples with
  `C:\Users\example\AppData\Local\...`.
- [ ] Run:

```powershell
git grep -n -I -E "C:\\\\Users\\\\developer|/Users/developer|/home/developer" -- .
```

  Expected: no matches.

### Task 6: Verify the Public-Ready Repository

- [ ] Run `npm run smoke` and expect `Repository smoke checks passed`.
- [ ] Parse and format-check all GitHub YAML with Prettier.
- [ ] Run `cargo deny --manifest-path src-tauri/Cargo.toml check licenses sources`.
- [ ] Run the existing complete frontend, Chromium, Rust, Clippy, format, npm audit, cargo audit,
  and `git diff --check` gates.
- [ ] Inspect `git status --short` and confirm no generated browser, build, credential, or local
  data files are untracked.
- [ ] Report the remaining external publication actions: create the GitHub repository, configure
  `origin`, enable private vulnerability reporting and branch protection, configure signing/OAuth
  secrets, and run a signed tagged release.
