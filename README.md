# StarTools

<p align="center">
  <img src="src-tauri/icons/app-icon-source.png" alt="StarTools logo" width="128" height="128">
</p>

StarTools is a Tauri desktop app for turning GitHub Stars into an AI-searchable personal repository library.

It syncs your starred repositories, runs AI-assisted repository analysis, builds a local semantic index, and lets you search your Stars by intent instead of only by name or topic.

For Chinese documentation, see [README.zh-CN.md](README.zh-CN.md).

## Features

- GitHub sign-in and Star synchronization.
- AI-assisted repository summaries and metadata enrichment.
- Semantic search across analyzed starred repositories.
- Background job center with progress, retry, and failure details.
- Account-scoped local SQLite and vector data.
- OpenAI, Anthropic, OpenAI-compatible, Ollama, and local FastEmbed support.
- Cross-platform packaging through Tauri: Windows NSIS, macOS DMG, Linux DEB and AppImage.

## Requirements

- Node.js and npm
- Rust stable toolchain
- Windows WebView2 Runtime
- Visual Studio C++ Build Tools on Windows

## Getting Started

Install frontend dependencies:

```powershell
npm --prefix frontend ci
```

StarTools uses GitHub Web OAuth. Create a GitHub OAuth App and register this exact callback URL:

```text
http://127.0.0.1/github/oauth/callback
```

Create an ignored local configuration file, then edit `.env` and fill in both
`STARTOOLS_GITHUB_CLIENT_ID` and `STARTOOLS_GITHUB_CLIENT_SECRET`:

```powershell
Copy-Item .env.example .env
```

**Process environment precedence:** Process environment variables override matching `.env` values.
OAuth credentials are compiled into the desktop app, so run `npm run dev` again or rebuild after
changing them.

**Release credential pair:** Every release build must receive both OAuth variables as repository
Secrets.

**Separate OAuth Apps:** Official releases and forks must each use their own OAuth App.

**Exposed Secret revocation:** Ignoring `.env` only prevents accidental source-control commits; it
cannot keep a desktop Client Secret confidential. Revoke and replace any Client Secret that has
been committed, logged, shared, or included in a published build.

Run the app:

```powershell
npm run dev
```

StarTools requests `read:user user:email` from GitHub by default.

## AI Configuration

Supported chat providers:

- OpenAI
- Anthropic
- OpenAI-compatible APIs
- Ollama

Supported embedding providers:

- OpenAI
- OpenAI-compatible APIs
- local FastEmbed models

For Ollama, choose `Ollama` in Settings, leave the API key blank, and use `http://localhost:11434` as the base URL or leave it blank for the default.

## Development

Run frontend checks:

```powershell
npm --prefix frontend run test
npm --prefix frontend run build
npm --prefix frontend run e2e
```

The Chromium workflow test requires a local browser installation. Run
`npm --prefix frontend exec playwright install chromium` once before the first E2E run.

Run Rust checks:

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full local verification workflow.

## Packaging

Build the package for the current operating system:

```powershell
npm run build
```

Release automation produces these platform artifacts:

- Windows: NSIS installer
- macOS: DMG disk image
- Linux: DEB package and AppImage

Packages are written below `src-tauri/target/release/bundle/`. Official Windows and macOS
artifacts must be signed; see the [release signing guide](docs/release/signing.md).

## Contributing

Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Security issues should be reported according to [SECURITY.md](SECURITY.md).

## License

StarTools is licensed under the [MIT License](LICENSE).
