# Changelog

All notable changes to StarTools are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0]

### Added

- GitHub OAuth sign-in and account-scoped starred repository synchronization.
- AI-assisted repository analysis with OpenAI, Anthropic, OpenAI-compatible, and Ollama chat
  providers.
- Local and remote embedding options with semantic search across analyzed repositories.
- Background job progress, retry, cancellation, and recovery support.
- Cross-platform Windows NSIS, macOS DMG, Linux DEB, and Linux AppImage release workflows.

### Security

- OS keyring-backed credential storage with compatibility migration for existing local settings.
- Restricted Tauri capabilities and WebView Content Security Policy.
- Automated secret, dependency vulnerability, license, and dependency source checks.

[Unreleased]: https://github.com/nicett/startools/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/nicett/startools/releases/tag/v0.1.0
