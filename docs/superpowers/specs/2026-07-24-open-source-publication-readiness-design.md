# Open Source Publication Readiness Design

## Goal

Prepare the existing StarTools repository for an initial public GitHub release without creating a
separate product, rewriting Git history, or changing runtime architecture.

## Chosen Approach

Use a minimal public-ready pass on the existing `codex/security-baseline` branch. Preserve the
current `nicett` maintainer, repository, publisher, and MIT copyright metadata. Add the missing
community and maintenance files, make release-facing documentation consistent with the current
cross-platform workflow, and add automated checks for dependency updates, dependency licenses,
and accidental secret disclosure.

## Scope

### Community Governance

- Add a concise code of conduct with a private enforcement-reporting path.
- Add structured bug and feature request forms.
- Add a pull request template with verification and security checklists.
- Add Dependabot configuration for npm, Cargo, and GitHub Actions.
- Add an initial changelog for version `0.1.0`.

### Security and Supply Chain

- Keep `SECURITY.md` centered on GitHub private vulnerability reporting and document expected
  response windows.
- Add a CI secret scan that examines repository history available to the workflow.
- Add `cargo-deny` policy for license and source checks. Existing RustSec auditing remains a
  separate CI step because its upstream advisory exceptions are already documented.
- Add a third-party dependency notice explaining where machine-readable dependency licenses are
  checked rather than maintaining a manually copied dependency list.

### Documentation Consistency

- Update README build and release sections for Windows, macOS, and Linux artifacts.
- Update contribution checks to include Chromium workflow tests, repository smoke checks, npm and
  Cargo audits, and license policy checks.
- Link release signing documentation and list the required external repository secrets.
- Correct the maintainer release flow so one tagged release publishes artifacts from a dedicated
  publish job.

### Privacy Cleanup

- Replace personal Windows home-directory examples in tracked design documents with neutral
  example paths.
- Keep historical account identifiers used as test fixtures and migration design examples. They
  are public identifiers and remain useful for explaining compatibility behavior.
- Do not delete the tracked Superpowers design history in this pass.

## Non-Goals

- Do not create or publish a GitHub repository automatically.
- Do not add a Git remote, push commits, configure branch protection, or enable GitHub private
  vulnerability reporting without explicit user authorization.
- Do not rewrite repository history or remove unreachable local Git objects.
- Do not manufacture signing certificates or claim Windows Authenticode/macOS notarization was
  validated without real credentials.
- Do not neutralize the current maintainer identity or turn StarTools into a generic template.

## Validation

- Repository smoke checks require every new governance and policy file and validate key workflow
  phrases.
- GitHub workflow YAML parses and formats successfully.
- `cargo deny check licenses sources` passes with the committed policy.
- Secret scanning runs locally when tooling is available and is mandatory in GitHub CI.
- Existing frontend, Chromium, Rust, Clippy, formatting, and dependency audit checks remain green.
- A final source scan confirms no personal Windows home path remains in tracked files.

## External Publication Checklist

After this repository pass is merged, publication still requires the maintainer to create or
confirm the GitHub repository, configure `origin`, enable private vulnerability reporting and
branch protection, add signing/OAuth repository secrets, and run a signed tagged release.
