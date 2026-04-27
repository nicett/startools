# Account Isolation Design

Date: 2026-04-24

## Summary

This design introduces explicit account isolation for the current multi-account GitHub workflow without immediately splitting storage into one SQLite database and one vector database per account.

The approved direction is the A/C path:

- implement strict account-scoped behavior now,
- preserve the current shared physical storage layout for this phase,
- add account-aware identifiers and boundaries so the system can later evolve into per-account physical storage without rewriting product logic again.

This design fixes the current ambiguity where the "current account" is inferred from the most recently updated row and where some product surfaces still behave globally even after the user signs out or switches accounts.

## Product Goals

This phase must achieve six outcomes:

1. The current GitHub account is explicit, not inferred indirectly.
2. Signing out stops the application from continuing to expose the previously active account as if it were still selected.
3. Switching from account A to account B scopes repository browsing, AI search, sync history, and repository task views to account B only.
4. Shared vector storage must no longer allow cross-account retrieval pollution in AI search results.
5. Existing repository and analysis data remains usable after the isolation upgrade.
6. The new boundaries should make a future move to per-account physical storage straightforward.

## Scope

This phase implements:

- explicit persisted `active_account_id`,
- account-scoped current-account resolution,
- logout behavior that clears the active account,
- sync runs scoped to an account,
- task center rows and counts scoped to the active account,
- dashboard counts scoped to the active account,
- AI finder result collection and semantic matching scoped to the active account,
- account-aware vector document identifiers,
- compatibility handling for already indexed legacy vector documents,
- regression coverage for account switching and sign-out behavior.

## Non-Goals

This phase does not implement:

- one SQLite database file per account,
- one LanceDB directory per account,
- physical migration of existing data into per-account directories,
- per-account storage usage reporting based on physical files,
- a UI for browsing historical inactive accounts,
- account-level access control beyond local app scoping.

## Problem Statement

The current architecture stores multiple GitHub accounts in the same database and relies on:

- `accounts.updated_at DESC` to pick the current account,
- `repositories.account_id` to scope repository records,
- local `repository_id` to distinguish analyses and vector documents.

This is not sufficient.

Current problems:

1. Signing out only clears the global GitHub token in settings. It does not clear the logical current account.
2. `current_account()` can still return the most recently updated historical account even after logout.
3. Sync history is global because `sync_runs` does not carry `account_id`.
4. Task center is global because task queries are not filtered through the active account.
5. Vector search is physically shared and logically filtered late, which can still reduce recall quality for the active account when another account's vectors occupy top search positions.

## Design Principles

1. Current account must be explicit and durable.
2. Every user-facing surface must either be scoped to the active account or clearly marked global.
3. Account-scoped behavior should be enforced at the backend contract boundary, not left to frontend assumptions.
4. Shared physical storage is acceptable only if logical isolation is strict and testable.
5. Identifiers introduced now must support later migration to per-account physical storage.

## Chosen Approach

We will keep one application SQLite database and one application vector store for this phase, but make all account selection and retrieval logic explicit and account-aware.

The key architectural decision is:

- current account selection becomes `active_account_id`,
- repository, sync, task, and semantic search flows use that explicit account id,
- vector documents gain account namespacing in their stable identifiers.

This gives us correct product behavior now while preserving a clean migration path to full physical isolation later.

## Data Model Changes

## App Settings

Extend `app_settings` with:

- `active_account_id INTEGER`

Semantics:

- on GitHub login success, set `github_token` and `active_account_id`,
- on sync, confirm the token belongs to the active account and keep it current,
- on logout, clear `github_token` and clear `active_account_id`,
- `github_configured` remains driven by token presence, but current-account-aware views must additionally require `active_account_id`.

The active account is therefore no longer "the newest row in `accounts`". It is a persisted singleton selection owned by settings.

## Accounts

The `accounts` table remains shared and continues to keep one row per GitHub login.

No destructive cleanup happens on logout.

This preserves the ability to:

- re-login into the same account and resume its local data,
- later add an account switcher if desired,
- migrate to per-account physical stores using stable account ids.

## Repositories

`repositories` already carries `account_id` and already uses `UNIQUE(account_id, github_id)`.

That model remains valid for this phase and becomes the foundation of isolation.

No schema change is required beyond ensuring all relevant queries use the explicit active account instead of inferred current account logic.

## Repo Analyses

`repo_analyses` remains keyed by local `repository_id`.

Because repository rows are already account-scoped, analysis rows remain logically isolated without needing a separate `account_id` column in this phase.

## Sync Runs

Add `account_id INTEGER` to `sync_runs`.

Every sync run must be created for one active account.

Effects:

- sync center only shows history for the active account,
- startup/manual sync status reflects the selected account only,
- sign-out should leave historical runs intact but hidden until that account is active again.

## Tasks

The `tasks` table remains physically shared.

Repository-related tasks continue storing `repository_id` in payload JSON.

Isolation rule:

- any task-center query must include only tasks whose referenced repository belongs to the active account.

This avoids a schema rewrite now while still producing account-correct task views.

## Vector Documents

The current vector doc id format is:

`repository:{repository_id}:repo_analysis_summary`

This becomes:

`account:{account_id}:repository:{repository_id}:repo_analysis_summary`

Rules:

- new index writes use the account-prefixed id,
- vector metadata stored in SQLite `vector_documents` still keeps `entity_type = repository` and `entity_id = repository_id`,
- AI search must only accept semantic hits that decode to the active account,
- compatibility code may still understand legacy repository-only ids during the migration window.

This is the most important A/C step because it gives future B-phase physical migration a stable account-aware vector identity model.

## Current Account Resolution

Replace the existing `current_account()` behavior.

Old behavior:

- select the most recently updated account row.

New behavior:

1. load `active_account_id` from settings,
2. if absent, return no active account,
3. if present, load that account row,
4. if the referenced account no longer exists, treat it as no active account and clear the invalid reference.

This change is the backbone of the isolation mechanism.

## Login, Logout, and Account Switching

## Login

On GitHub login:

1. exchange OAuth code for token,
2. fetch current GitHub user,
3. upsert the account row by login,
4. persist `github_token`,
5. persist `active_account_id = that account id`,
6. request sync for that active account.

## Logout

On logout:

1. clear `github_token`,
2. clear `active_account_id`,
3. stop showing repository/task/sync data as active-session data,
4. keep stored account rows, repositories, analyses, sync history, and vector docs in place.

This means logout becomes "end active session" instead of "delete user data".

## Re-login Into Another Account

If the user logs out from A and logs into B:

- B becomes the new `active_account_id`,
- repository views, AI search, sync center, and task center switch to B,
- A's data remains in storage but is not visible through active-account-scoped surfaces.

## Sync Flow

`SyncSupervisor` should no longer operate as "sync whatever token is in settings and later infer the account".

Instead:

1. resolve the active account from settings,
2. read the GitHub token from settings,
3. fetch `current_user` from GitHub,
4. verify that the token's GitHub login matches the active account's login,
5. create a sync run with that `account_id`,
6. sync repositories only for that account id.

If token identity does not match the active account, the sync must fail fast and force the session back into a not-configured state rather than silently syncing into the wrong account.

## Dashboard, Browse, Detail, and AI Search

## Dashboard

Dashboard counts already partially scope by account.

After this change, dashboard account-dependent fields must always derive from `active_account_id`, not from "latest updated account".

If there is no active account:

- `github_login` is null,
- repository counts are zero,
- last synced time is null,
- repository progress counts are zero.

## Repository Browse and Detail

Browse and detail routes must continue to enforce that a repository belongs to the active account.

This behavior already exists in several places and must be preserved consistently after the active-account refactor.

## AI Search

AI finder currently:

- loads repositories for the current account,
- performs vector search globally,
- maps semantic hits back to repository ids.

This phase changes AI finder so that semantic matching is active-account-scoped in two layers:

1. only active-account repositories are candidate rows,
2. only vector hits whose decoded account id matches the active account are accepted.

For legacy vectors without account prefix, the compatibility rule is:

- allow them only when the referenced repository id belongs to the active account and there is no account-aware replacement yet.

That keeps current installations usable while gradually moving the index to the new namespace.

## Task Center Isolation

Task center must stop being global.

Required behavior:

- overview counts count only repository tasks tied to repositories owned by the active account,
- list rows include only tasks whose payload repository belongs to the active account,
- if there is no active account, task center shows zero overview counts and no rows.

This applies to:

- all,
- running,
- failed,
- recently completed counts.

## Sync Center Isolation

Sync center must show:

- current run for the active account only,
- latest completed run for the active account only,
- history rows for the active account only.

If there is no active account, sync center should behave as empty rather than showing another account's history.

## Storage Usage in This Phase

Because physical storage remains shared in A/C, storage telemetry remains application-global in this phase.

That means:

- SQLite usage is the total shared database size,
- vector usage is the total shared vector-store size,
- per-account byte reporting is intentionally deferred until B.

The settings UI may later add explanatory wording like:

- "Current storage usage reflects the shared local app database and vector index."

This avoids presenting misleading per-account storage numbers before physical separation exists.

## Migration Strategy

## Database Migration

Add columns:

- `app_settings.active_account_id`
- `sync_runs.account_id`

Backfill rules:

1. if `app_settings.github_token` is set and a historical `current_account()` would resolve one account, initialize `active_account_id` to that account's id,
2. for existing `sync_runs`, leave `account_id` null,
3. account-scoped sync center queries ignore legacy rows with null `account_id` unless a fallback mode is explicitly needed.

For this phase, the preferred behavior is conservative:

- old global sync history is not reassigned heuristically,
- only new sync runs are guaranteed account-scoped.

## Vector Migration

No full rewrite job is required before shipping.

Instead:

- new analysis-triggered vector indexing writes account-prefixed ids,
- search accepts both legacy and new ids during transition,
- repeated analysis gradually replaces legacy vectors with account-aware ones.

This keeps rollout low-risk and avoids a blocking background migration.

## Error Handling

The system should fail closed instead of leaking cross-account state.

Examples:

- missing `active_account_id`: treat as signed out,
- token present but `active_account_id` absent: signed out / misconfigured state,
- `active_account_id` points to missing account: clear it and treat as signed out,
- sync token resolves to a different GitHub login than the active account: abort sync and return a clear configuration error,
- vector hit decodes to another account: ignore it.

## Testing

This phase requires coverage for:

- login sets `active_account_id`,
- logout clears `active_account_id`,
- current-account resolution does not fall back to "most recently updated account",
- browse payloads return only repositories for the active account,
- repository detail rejects repository ids from inactive accounts,
- sync runs created after the change carry `account_id`,
- sync center only returns runs for the active account,
- task center overview and rows only include repositories for the active account,
- AI finder ignores semantic hits from another account,
- legacy vector ids remain readable during transition for the owning active account,
- switching from account A to B hides A data without deleting it.

## Rollout Notes

Implementation should be incremental:

1. introduce `active_account_id` and make account resolution explicit,
2. scope sync history and task center,
3. add account-aware vector ids and compatibility parsing,
4. update AI finder semantic filtering,
5. add regression tests around login/logout/account switch flows.

This order gives correct product behavior early while keeping search compatibility intact during the vector-id transition.

## Future B-Phase Path

Once A/C is stable, moving to full physical isolation becomes a storage-routing problem rather than a product-logic rewrite.

B would then:

- place SQLite under an account-specific directory,
- place vector DB under an account-specific directory,
- compute storage telemetry per account physically,
- optionally add an account switcher UI.

The important result of this design is that product logic, identifiers, and payload contracts will already be account-aware before that physical split happens.
