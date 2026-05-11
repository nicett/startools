# Release Packaging P1 Design

## Goal

Make StarTools produce a Windows desktop installer and provide a GitHub tag-based release workflow suitable for an initial open-source release.

## Scope

This P1 pass covers:

- Tauri bundle metadata and Windows NSIS installer configuration.
- A GitHub Actions release workflow triggered by version tags.
- README documentation for local packaging and release tags.
- Local verification that the configured bundle can be built on Windows.

Code signing, updater artifacts, macOS/Linux packaging, installer art, and website-grade screenshots remain future work.

## Design

The Tauri bundle target is `nsis` only. This keeps the first release practical for the current Windows development environment and avoids implying unsupported macOS/Linux release quality.

The bundle uses existing project metadata: product name `StarTools`, version `0.1.0`, MIT license, repository homepage, and publisher `nicett`. The installer is current-user mode so it does not require elevated installation by default.

The release workflow runs on `v*` tags, builds on `windows-latest`, and uploads generated installer artifacts to a GitHub Release. GitHub OAuth credentials are optional build-time secrets; the app still supports entering OAuth credentials in Settings when secrets are not configured.

## Verification

- `npm run build` must complete locally and generate a Windows bundle.
- CI workflow remains valid YAML and keeps normal push/PR validation separate from release builds.
- `git diff --check` must report no errors.
