# Contributing to StarTools

## Development Setup

Install dependencies:

```powershell
npm --prefix frontend ci
```

Run the app:

```powershell
npm run dev
```

For GitHub login, create a GitHub OAuth App with this loopback callback URL:

```text
http://127.0.0.1/github/oauth/callback
```

StarTools binds a free local port when sign-in starts and sends that port in the OAuth redirect URI. GitHub's loopback redirect matching does not require the runtime port to match the port in the app settings.

Then either enter the client ID and client secret in Settings, or provide them at build time:

```powershell
$env:STARTOOLS_GITHUB_CLIENT_ID='your-client-id'
$env:STARTOOLS_GITHUB_CLIENT_SECRET='your-client-secret'
npm run dev
```

## Before Opening a Pull Request

Run the same checks used by CI:

```powershell
npm --prefix frontend run test
npm --prefix frontend run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm --prefix frontend audit --audit-level=moderate
git diff --check
```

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

The release workflow builds the Windows installer and uploads the generated artifact. To embed OAuth credentials in official builds, configure these repository secrets before creating the tag:

- `STARTOOLS_GITHUB_CLIENT_ID`
- `STARTOOLS_GITHUB_CLIENT_SECRET`
