# Open Source P0 Readiness Design

## Goal

Prepare StarTools for a first public GitHub release by resolving the minimum legal, metadata, configuration, security, and automation gaps found during the release readiness review.

## Scope

This P0 pass covers:

- MIT license file and package metadata.
- GitHub OAuth scope reduction and documentation.
- Ollama startup readiness consistency.
- README setup instructions for GitHub OAuth, Ollama, and verification.
- Basic security and contribution documentation.
- GitHub Actions CI for frontend and Rust checks.

Tauri installer signing, release artifacts, screenshots, and long-form architecture docs remain P1/P2 work.

## Design

Use a small, conservative release-readiness layer instead of changing product architecture. Runtime behavior changes are limited to one bug fix: startup repository work should accept Ollama chat settings without requiring a chat API key, matching the Settings UI and chat client validation.

GitHub OAuth should request the smallest default scope that supports public Star workflows: `read:user user:email`. Private repository support can be revisited later with an explicit opt-in scope design.

Documentation should tell new contributors how to configure a GitHub OAuth App, how to use compile-time OAuth environment variables, how to configure Ollama, and which commands prove the project is healthy.

CI should run on pull requests and pushes to `master`, using the existing lockfiles and the same validation commands used locally.

## Verification

- Targeted Rust test proves Ollama startup readiness does not require a chat API key.
- Full Rust clippy and test suite pass.
- Frontend test and build pass.
- `npm audit --audit-level=moderate` reports no vulnerabilities.
- `git diff --check` reports no whitespace errors.
