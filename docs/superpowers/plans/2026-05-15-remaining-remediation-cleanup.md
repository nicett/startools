# Remaining Remediation Cleanup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish the remaining cleanup items after the security and reliability remediation pass while keeping behavior stable.

**Architecture:** Treat this as a sequence of small, independently verifiable refactors and guardrail improvements. Production behavior should not change unless a task explicitly removes dormant frontend code or strengthens smoke checks. Each task ends with targeted verification and a commit.

**Tech Stack:** Rust, Tauri 2, sqlx, tokio, React, TypeScript, Vite, Vitest, Node smoke scripts, cargo-audit.

---

## Current Remaining Scope

Already remediated items include API key exposure in settings payloads, Ollama analyzer eligibility, poisoned lock handling, bootstrap account configuration, OAuth callback port allocation, CSP/capability config, blocking filesystem calls, job lock expiry, query batching/indexes, React error boundary, dark mode styling, i18n cleanup, and command module decomposition.

This plan covers the remaining work that is still worth doing in this branch:

- Move the large embedded Rust command tests out of `src-tauri/src/commands.rs`.
- Remove or deliberately retain dormant frontend components after verifying there are no production imports.
- Split the remaining `frontend/src/App.tsx` shell into smaller components without changing app behavior.
- Document the legacy plaintext secret columns that remain only for migration compatibility.
- Strengthen the smoke script so it checks active architecture instead of stale file existence.
- Run the full verification set and record release-level manual validation gaps.

## Execution Status

Completed on `master` at `ea90f2e6`.

Implemented commits:

- `f14273ee` `docs: add remaining remediation cleanup plan`
- `ae1b28a4` `refactor: move command tests`
- `34c677ae` `refactor: remove dormant frontend components`
- `24cc9086` `refactor: split app shell`
- `ea90f2e6` `docs: document secret storage behavior`

Fresh verification after merging to `master`:

- `npm --prefix frontend run test`: 16 test files, 153 tests passed.
- `npm --prefix frontend run build`: passed.
- `npm run smoke`: passed.
- `cargo test --manifest-path src-tauri/Cargo.toml`: passed.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: passed.
- `cargo audit --file src-tauri/Cargo.lock --ignore RUSTSEC-2023-0071`: exit code 0 with allowed transitive dependency warnings.

Remaining release-level checks are documented in `docs/release/manual-validation.md`.

## File Structure

- `src-tauri/src/commands.rs`: keep command registrations and command handlers only; replace the inline test module with `#[cfg(test)] mod tests;`.
- `src-tauri/src/commands/tests.rs`: contains command contract/unit tests moved from `commands.rs`.
- `frontend/src/App.tsx`: keep data orchestration hooks and top-level state.
- `frontend/src/components/AppShell.tsx`: owns authenticated layout switching, top navigation, and empty/error/loading shell states.
- `frontend/src/components/WorkspaceContent.tsx`: renders repository browser and AI finder panel for the home workspace.
- `frontend/src/components/WorkspaceDrawers.tsx`: renders activity and background job drawers.
- `frontend/src/components/HomeTopBar.tsx`, `ProgressPanel.tsx`, `SearchBox.tsx`, `SearchResults.tsx`: remove if `rg` confirms no production imports.
- `frontend/src/__tests__/progress-panel.test.tsx`, `search-box.test.tsx`, `search-results.test.tsx`: remove with the dormant components, because standalone tests for unused production components do not protect shipped behavior.
- `scripts/e2e-smoke.mjs`: update required file list and add architecture assertions that match the current module split.
- `docs/security/secret-storage.md`: document keyring-backed secret storage, legacy SQLite column behavior, and manual validation steps.

## Task 1: Move Command Tests Out of `commands.rs`

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Create: `src-tauri/src/commands/tests.rs`

- [ ] **Step 1: Move the existing inline test module**

Create `src-tauri/src/commands/tests.rs` with the exact contents currently inside `#[cfg(test)] mod tests { ... }` in `src-tauri/src/commands.rs`, excluding only the outer module wrapper.

- [ ] **Step 2: Replace the inline module with a module declaration**

In `src-tauri/src/commands.rs`, replace the entire inline test module with:

```rust
#[cfg(test)]
mod tests;
```

- [ ] **Step 3: Import command internals directly from the sibling test module**

In `src-tauri/src/commands/tests.rs`, use direct imports so the test file does not rely on test-only re-exports from `commands.rs`:

```rust
use super::external_url::validate_external_url;
use super::oauth_callback::{callback_locale, github_callback_html, github_callback_url_for_port};
use super::oauth_config::{resolve_github_oauth_credentials, EmbeddedGitHubOAuthConfig};
use super::settings_commands::load_settings_payload_for_state;
use super::settings_merge::{merge_settings, merge_settings_patch, non_empty};
use super::settings_payload::load_settings_payload;
use super::sync_payload::request_sync_payload;
use super::{sanitize_command_error, sanitize_purge_command_error, SettingsPatchInput};
```

If the `mount_active_account_into_state_hot_swaps_controller_only_session` test still calls `super::mount_active_account_into_state`, change it to:

```rust
use super::account_session::mount_active_account_into_state;
```

and call `mount_active_account_into_state(&state, &app_data_dir).await.unwrap();`.

- [ ] **Step 4: Remove stale test-only imports from `commands.rs`**

Delete these imports if they become unused:

```rust
#[cfg(test)]
use oauth_callback::{callback_locale, github_callback_html, github_callback_url_for_port};
#[cfg(test)]
use settings_merge::{merge_settings, merge_settings_patch};
```

Keep `use settings_merge::non_empty;` because sibling command modules import it through `super::non_empty`.

- [ ] **Step 5: Verify and commit**

Run:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml commands::tests -- --test-threads=1
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests -- --test-threads=1
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git diff --check
git add src-tauri/src/commands.rs src-tauri/src/commands/tests.rs
git commit -m "refactor: move command tests"
```

Expected: all commands exit with code 0.

## Task 2: Remove Dormant Frontend Components

**Files:**
- Delete if still production-unused: `frontend/src/components/HomeTopBar.tsx`
- Delete if still production-unused: `frontend/src/components/ProgressPanel.tsx`
- Delete if still production-unused: `frontend/src/components/SearchBox.tsx`
- Delete if still production-unused: `frontend/src/components/SearchResults.tsx`
- Delete with removed components: `frontend/src/__tests__/progress-panel.test.tsx`
- Delete with removed components: `frontend/src/__tests__/search-box.test.tsx`
- Delete with removed components: `frontend/src/__tests__/search-results.test.tsx`
- Modify: `scripts/e2e-smoke.mjs`

- [ ] **Step 1: Reconfirm there are no production imports**

Run:

```powershell
rg -n "HomeTopBar|ProgressPanel|SearchBox|SearchResults" frontend/src scripts
```

Expected before deletion: references are limited to component definitions, their standalone tests, and `scripts/e2e-smoke.mjs`.

- [ ] **Step 2: Remove the dormant files**

Delete:

```text
frontend/src/components/HomeTopBar.tsx
frontend/src/components/ProgressPanel.tsx
frontend/src/components/SearchBox.tsx
frontend/src/components/SearchResults.tsx
frontend/src/__tests__/progress-panel.test.tsx
frontend/src/__tests__/search-box.test.tsx
frontend/src/__tests__/search-results.test.tsx
```

- [ ] **Step 3: Update smoke required file list**

In `scripts/e2e-smoke.mjs`, remove this stale required file entry:

```js
"frontend/src/components/ProgressPanel.tsx",
```

Ensure the list includes active split files after Task 3:

```js
"frontend/src/components/AppShell.tsx",
"frontend/src/components/WorkspaceContent.tsx",
"frontend/src/components/WorkspaceDrawers.tsx",
```

If Task 2 is completed before Task 3, add the new entries during Task 3 instead.

- [ ] **Step 4: Verify and commit**

Run:

```powershell
npm --prefix frontend run test -- --run
npm run smoke
git diff --check
git add frontend/src scripts/e2e-smoke.mjs
git commit -m "refactor: remove dormant frontend components"
```

Expected: Vitest and smoke checks pass.

## Task 3: Split the Remaining App Shell

**Files:**
- Modify: `frontend/src/App.tsx`
- Create: `frontend/src/components/AppShell.tsx`
- Create: `frontend/src/components/WorkspaceContent.tsx`
- Create: `frontend/src/components/WorkspaceDrawers.tsx`
- Modify: `scripts/e2e-smoke.mjs`

- [ ] **Step 1: Create workspace content component**

Create `frontend/src/components/WorkspaceContent.tsx`:

```tsx
import { AiFinderPanel } from "./AiFinderPanel";
import { RepositoryBrowser } from "./RepositoryBrowser";
import type { RepositoryBrowserProps } from "./RepositoryBrowser";
import type { AiFinderPanelProps } from "./AiFinderPanel";

interface WorkspaceContentProps {
  repositoryBrowser: RepositoryBrowserProps;
  aiFinderPanel: AiFinderPanelProps;
}

export function WorkspaceContent({
  repositoryBrowser,
  aiFinderPanel,
}: WorkspaceContentProps) {
  return (
    <div className="workspace-grid">
      <RepositoryBrowser {...repositoryBrowser} />
      <AiFinderPanel {...aiFinderPanel} />
    </div>
  );
}
```

If `RepositoryBrowserProps` or `AiFinderPanelProps` are not exported yet, export the existing prop interfaces from their component files without changing their fields.

- [ ] **Step 2: Create workspace drawers component**

Create `frontend/src/components/WorkspaceDrawers.tsx`:

```tsx
import { ActivityDrawer } from "./ActivityDrawer";
import { BackgroundJobsDrawer } from "./BackgroundJobsDrawer";
import type { ActivityCenterPayload, JobCenterPayload } from "../types";

interface WorkspaceDrawersProps {
  isActivityDrawerOpen: boolean;
  isBackgroundJobsDrawerOpen: boolean;
  activityCenter: ActivityCenterPayload | null;
  jobCenter: JobCenterPayload | null;
  onCloseActivityDrawer: () => void;
  onCloseBackgroundJobsDrawer: () => void;
  onOpenActivityDrawer: () => void;
}

export function WorkspaceDrawers({
  isActivityDrawerOpen,
  isBackgroundJobsDrawerOpen,
  activityCenter,
  jobCenter,
  onCloseActivityDrawer,
  onCloseBackgroundJobsDrawer,
  onOpenActivityDrawer,
}: WorkspaceDrawersProps) {
  return (
    <>
      <ActivityDrawer
        open={isActivityDrawerOpen}
        payload={activityCenter}
        onClose={onCloseActivityDrawer}
      />
      <BackgroundJobsDrawer
        payload={jobCenter}
        isOpen={isBackgroundJobsDrawerOpen}
        onClose={onCloseBackgroundJobsDrawer}
        onOpenActivityCenter={onOpenActivityDrawer}
      />
    </>
  );
}
```

Adjust prop names to exactly match the current `ActivityDrawer` and `BackgroundJobsDrawer` component contracts.

- [ ] **Step 3: Create app shell component**

Extract the non-hook render branches from `frontend/src/App.tsx` into `frontend/src/components/AppShell.tsx`. The component should accept plain props for:

```ts
type ViewMode = "home" | "settings";

interface AppShellProps {
  viewMode: ViewMode;
  mountedAccount: unknown;
  sessionError: string | null;
  isLoadingSession: boolean;
  children: React.ReactNode;
  settingsView: React.ReactNode;
  drawers: React.ReactNode;
  onShowHome: () => void;
  onShowSettings: () => void;
  onOpenActivityCenter: () => void;
  onOpenBackgroundJobsDrawer: () => void;
}
```

Replace `unknown` with the actual exported mounted account type used by the current hooks. Keep all visible text and class names identical during extraction.

- [ ] **Step 4: Wire `App.tsx` through the new components**

Keep `App.tsx` responsible for state, hooks, polling, and callbacks. Replace the inline JSX branches with:

```tsx
return (
  <AppShell
    viewMode={viewMode}
    mountedAccount={mountedAccount}
    sessionError={sessionError}
    isLoadingSession={isLoadingSession}
    settingsView={settingsPage}
    drawers={drawers}
    onShowHome={() => setViewMode("home")}
    onShowSettings={() => setViewMode("settings")}
    onOpenActivityCenter={() => setIsActivityDrawerOpen(true)}
    onOpenBackgroundJobsDrawer={() => setIsBackgroundJobsDrawerOpen(true)}
  >
    <WorkspaceContent
      repositoryBrowser={repositoryBrowserProps}
      aiFinderPanel={aiFinderPanelProps}
    />
  </AppShell>
);
```

Use the exact local variable names that exist in `App.tsx`; do not introduce new state.

- [ ] **Step 5: Strengthen smoke script for the new architecture**

Add these entries to `required` in `scripts/e2e-smoke.mjs`:

```js
"frontend/src/components/AppShell.tsx",
"frontend/src/components/WorkspaceContent.tsx",
"frontend/src/components/WorkspaceDrawers.tsx",
```

Add an assertion that `frontend/src/App.tsx` imports each new component:

```js
const appSource = readFileSync(join(process.cwd(), "frontend/src/App.tsx"), "utf8");
for (const symbol of ["AppShell", "WorkspaceContent", "WorkspaceDrawers"]) {
  if (!appSource.includes(symbol)) {
    failures.push(`frontend/src/App.tsx must use ${symbol}.`);
  }
}
```

- [ ] **Step 6: Verify and commit**

Run:

```powershell
npm --prefix frontend run test -- --run
npm --prefix frontend run build
npm run smoke
git diff --check
git add frontend/src scripts/e2e-smoke.mjs
git commit -m "refactor: split app shell"
```

Expected: tests, build, and smoke checks pass.

## Task 4: Document Legacy Secret Storage Columns

**Files:**
- Create: `docs/security/secret-storage.md`
- Modify: `scripts/e2e-smoke.mjs`

- [ ] **Step 1: Add security documentation**

Create `docs/security/secret-storage.md` with:

```md
# Secret Storage

StarTools stores GitHub tokens, GitHub OAuth client secrets, chat API keys, and embedding API keys in the OS keyring through `src-tauri/src/storage/secrets.rs`.

SQLite columns with historical secret names remain in the schema for migration compatibility. Current write paths store non-secret settings in SQLite, write secrets to the keyring, and clear legacy plaintext columns after hydration or upsert. The legacy columns must stay empty or NULL after normal application startup.

Manual release validation:

1. Save GitHub and AI provider credentials from the settings UI.
2. Restart the app and verify the settings UI reports the credentials as configured without displaying secret values.
3. Inspect the active SQLite database and verify these fields are empty or NULL: `app_settings.github_client_secret`, `app_settings.github_token`, `app_settings.chat_api_key`, `app_settings.embedding_api_key`, and `accounts.github_token`.
4. Verify the credentials still work after restart, proving they were loaded from the OS keyring.
```

- [ ] **Step 2: Add smoke coverage for the documentation**

Add this required file to `scripts/e2e-smoke.mjs`:

```js
"docs/security/secret-storage.md",
```

Add this assertion:

```js
const secretStorageDoc = readFileSync(
  join(process.cwd(), "docs/security/secret-storage.md"),
  "utf8",
);
for (const phrase of ["OS keyring", "migration compatibility", "Manual release validation"]) {
  if (!secretStorageDoc.includes(phrase)) {
    failures.push(`Secret storage documentation must mention ${phrase}.`);
  }
}
```

- [ ] **Step 3: Verify and commit**

Run:

```powershell
npm run smoke
git diff --check
git add docs/security/secret-storage.md scripts/e2e-smoke.mjs
git commit -m "docs: document secret storage behavior"
```

Expected: smoke checks pass.

## Task 5: Final Full Verification

**Files:**
- Modify only if verification exposes a concrete failure.

- [ ] **Step 1: Run frontend verification**

Run:

```powershell
npm --prefix frontend run test -- --run
npm --prefix frontend run build
npm run smoke
```

Expected: all commands exit with code 0.

- [ ] **Step 2: Run Rust verification**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo audit --file src-tauri/Cargo.lock --ignore RUSTSEC-2023-0071
```

Expected: all commands exit with code 0. `RUSTSEC-2023-0071` remains ignored only because it is a known transitive issue from the current Tauri stack.

- [ ] **Step 3: Record manual validation gaps**

If no automated failures remain, report these manual checks as still pending:

```text
- GitHub OAuth login on a real desktop session.
- Ollama analysis with no chat API key configured.
- OS keyring persistence on Windows, macOS, and Linux.
- Tauri release installer smoke tests on each supported platform.
```

- [ ] **Step 4: Commit only if files changed**

If verification forced fixes, commit them with a precise message. If no files changed, do not create an empty commit.

Run:

```powershell
git status --short
```

Expected: clean worktree before final handoff.

## Completion Criteria

- `src-tauri/src/commands.rs` no longer contains the large inline test module.
- Dormant frontend components are either removed or explicitly retained with production imports.
- `frontend/src/App.tsx` is smaller and delegates render-only sections to focused components.
- Secret storage behavior and remaining legacy SQLite columns are documented.
- Smoke checks verify the current architecture rather than removed/stale files.
- Targeted tests, full frontend build, Rust tests, clippy, and cargo audit have passing results or documented external blockers.
