# Contributing to StarTools

## Development Setup

Install dependencies:

```powershell
npm --prefix frontend ci
```

GitHub login uses GitHub Web OAuth. Create a GitHub OAuth App and register this exact callback URL:

```text
http://127.0.0.1/github/oauth/callback
```

Create the ignored local credential file, edit `.env`, and set both
`STARTOOLS_GITHUB_CLIENT_ID` and `STARTOOLS_GITHUB_CLIENT_SECRET` before compiling:

```powershell
Copy-Item .env.example .env
npm run dev
```

**Process environment precedence:** Process environment variables override matching `.env` values.
Because the credentials are build inputs, restart `npm run dev` or rebuild after changing them.

**Release credential pair:** Every release build must receive both OAuth variables as repository
Secrets.

**Separate OAuth Apps:** Official releases use the official project's OAuth App, while fork
maintainers must create and configure their own OAuth App.

**Exposed Secret revocation:** Ignoring `.env` prevents accidental commits but cannot keep a Client
Secret embedded in a desktop app confidential. Revoke and replace any Client Secret that has been
committed, logged, shared, or included in a published build.

## Before Opening a Pull Request

Install Chromium for the workflow test once:

```powershell
npm --prefix frontend exec playwright install chromium
```

Run the complete repository verification suite:

```powershell
npm --prefix frontend run test
npm --prefix frontend run build
npm --prefix frontend run e2e
npm run smoke
npm --prefix frontend audit --audit-level=moderate
cargo audit --file src-tauri/Cargo.lock --ignore RUSTSEC-2023-0071
cargo deny --manifest-path src-tauri/Cargo.toml check licenses sources
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
git diff --check
```

Install `cargo-audit` and `cargo-deny` before running the Rust dependency checks. The ignored
`RUSTSEC-2023-0071` advisory is reachable only through the disabled SQLx MySQL feature; CI verifies
the active SQLite build separately.

## Code Guidelines

- Keep user data account-scoped.
- Keep long-running work in the Job/JobItem background pipeline.
- Do not reintroduce legacy task queue execution.
- Do not log API keys, GitHub tokens, OAuth secrets, or full local credential payloads.
- Add focused tests for behavior changes.

## Commit Hygiene

Keep commits focused. Do not commit generated build output, local app data, vector indexes, `.env` files, or dependency directories.

## Maintainer Release Flow

GitHub Releases are created from version tags:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

The release workflow first runs the verification gate, then builds a Windows NSIS installer, a
macOS DMG, and Linux DEB/AppImage packages. It publishes only after every platform bundle succeeds.
Configure these repository secrets before creating the tag.

Required GitHub Web OAuth build credentials:

- `STARTOOLS_GITHUB_CLIENT_ID`
- `STARTOOLS_GITHUB_CLIENT_SECRET`

Both values must be configured as repository Secrets before a release build. Official releases use
the official project's OAuth App, while fork maintainers must create and configure their own OAuth
App. The registered callback URL remains `http://127.0.0.1/github/oauth/callback`.

Windows signing:

- `WINDOWS_CERTIFICATE`
- `WINDOWS_CERTIFICATE_PASSWORD`

macOS signing and notarization:

- `APPLE_CERTIFICATE`
- `APPLE_CERTIFICATE_PASSWORD`
- `APPLE_API_ISSUER`
- `APPLE_API_KEY`
- `APPLE_API_KEY_P8`

Windows and macOS release jobs intentionally fail when signing credentials are absent. See
[docs/release/signing.md](docs/release/signing.md) for credential formats and validation steps.
