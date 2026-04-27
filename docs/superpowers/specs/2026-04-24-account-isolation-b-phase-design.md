# Account Isolation B-Phase Design

Date: 2026-04-24

## Summary

This design upgrades the current account-isolated application from shared physical storage with strict logical isolation into full per-account physical storage.

Phase A/C is already complete:

- the current account is explicit via `active_account_id`,
- sync history, task views, repository browsing, and AI search are scoped to the active account,
- repository vector identifiers are account-aware.

Phase B changes the storage model itself:

- each GitHub account gets its own SQLite database file,
- each GitHub account gets its own vector database directory,
- storage routing becomes account-aware at runtime,
- storage usage reporting can become physically accurate per account.

The approved migration rule for this installation is:

- the existing shared storage becomes the default storage library for GitHub user `nicett`,
- the stable GitHub user id for `nicett` is `1000001`,
- no bulk cross-account migration is attempted for any other future account,
- new or different accounts get fresh isolated storage from first use.

## Product Goals

This phase must achieve five outcomes:

1. Physical storage isolation matches the logical account isolation already implemented.
2. The existing shared library is preserved and re-homed as the `nicett` account library without duplicating or reimporting data.
3. New accounts start with empty isolated databases and vector stores.
4. Settings storage telemetry can report per-account SQLite and vector usage accurately.
5. Runtime account switching becomes a storage-routing operation instead of a data-filtering operation.

## Scope

This phase implements:

- stable GitHub identity based on `github_user_id`,
- per-account storage directories,
- one SQLite database per account,
- one vector database directory per account,
- bootstrap migration of the current shared storage into `nicett`'s account library,
- runtime storage selection based on the active account,
- per-account storage usage reporting,
- account-aware app startup behavior when no account is active,
- regression coverage for storage routing and bootstrap migration.

## Non-Goals

This phase does not implement:

- merging multiple historical accounts from the old shared database into separate physical libraries,
- background heuristics to infer ownership of legacy rows for non-`nicett` users,
- cloud sync of account libraries,
- encryption at rest,
- UI for importing/exporting account libraries,
- deletion workflows for account libraries.

## Current State

The application currently stores data at:

- SQLite: `C:\Users\developer\AppData\Local\com.startools.desktop\startools.sqlite`
- vectors: `C:\Users\developer\AppData\Local\com.startools.desktop\startools-search.lancedb`

That shared storage already contains the user's working repository library, AI analyses, sync history, and vector index.

The active product contract is already account-aware, so B-phase does not need to redesign product semantics. It only needs to route those semantics to physically separate storage.

## Identity Model

## Stable Account Key

The stable external identity key becomes:

- `github_user_id INTEGER NOT NULL UNIQUE`

`github_login` remains useful, but only as mutable display metadata.

Reason:

- GitHub usernames can change.
- GitHub numeric user ids are stable.
- physical storage should never depend on a mutable profile name.

## Local Account Row

The shared controller database continues to keep a lightweight `accounts` registry, but identity uniqueness changes from:

- old: `github_login`

to:

- new: `github_user_id`

Recommended fields for the shared registry:

- `id`
- `github_user_id`
- `github_login`
- `github_token`
- `storage_key`
- `created_at`
- `updated_at`

`storage_key` is the stable local directory key used to resolve the account's physical storage location.

## Storage Key

For this phase, use:

- `storage_key = github_user_id`

That yields paths such as:

- `accounts/1000001/app.sqlite`
- `accounts/1000001/vectors/`

This avoids an unnecessary second stable identifier and keeps recovery/debugging simple.

## Storage Layout

Base app-data directory remains:

- `C:\Users\developer\AppData\Local\com.startools.desktop\`

New per-account layout:

- `accounts/<storage_key>/app.sqlite`
- `accounts/<storage_key>/vectors/`

Examples:

- `C:\Users\developer\AppData\Local\com.startools.desktop\accounts\1000001\app.sqlite`
- `C:\Users\developer\AppData\Local\com.startools.desktop\accounts\1000001\vectors\`

Legacy shared paths:

- `startools.sqlite`
- `startools-search.lancedb`

These become migration inputs only. They are no longer normal runtime storage after B-phase bootstrap completes.

## Architecture

## Shared Controller Storage vs Account Storage

B-phase should separate storage responsibilities into two layers:

1. Shared controller storage
2. Per-account application storage

### Shared Controller Storage

Purpose:

- hold lightweight global app state needed before an account library is mounted.

Contents:

- `app_settings`
- `accounts`
- `active_account_id`
- migration bookkeeping
- optional local metadata about account-library locations

This controller database should stay small and global.

Recommended path:

- `C:\Users\developer\AppData\Local\com.startools.desktop\controller.sqlite`

### Per-Account Application Storage

Purpose:

- hold all account-owned repositories and derived data.

Contents:

- `repositories`
- `repository_topics`
- `repo_contexts`
- `repo_analyses`
- `collections`
- `collection_items`
- `usage_records`
- `sync_runs`
- `sync_run_changes`
- `tasks`
- `vector_documents`

This means the old account-scoping columns inside the account database are no longer needed for physical isolation, but removing them is optional.

## Runtime Routing Model

At runtime:

1. open the shared controller database,
2. read `active_account_id`,
3. resolve the corresponding account row,
4. map that row to `accounts/<storage_key>/app.sqlite` and `accounts/<storage_key>/vectors/`,
5. construct the account-scoped `Db`, vector store, and supervisors from those paths.

If there is no active account:

- open only the controller database,
- do not mount an account database,
- repository/task/sync/search surfaces behave as signed out,
- settings page remains available.

## Data Placement Rules

## Data That Moves Into Account Databases

The following tables become per-account physical data:

- `repositories`
- `repository_topics`
- `repo_contexts`
- `repo_analyses`
- `vector_documents`
- `collections`
- `collection_items`
- `usage_records`
- `sync_runs`
- `sync_run_changes`
- `tasks`

## Data That Stays Global

The following stays in the shared controller database:

- `app_settings`
- `accounts`

## Account Columns After B-Phase

Physical separation makes some columns logically redundant inside account databases.

Examples:

- `repositories.account_id`
- `sync_runs.account_id`

Recommended approach for B-phase:

- keep these columns initially for compatibility and lower-risk migration,
- stop depending on them for isolation,
- optionally remove them in a later cleanup phase once B-phase is stable.

This keeps migration simpler and avoids unnecessary schema churn during the storage split.

## Bootstrap Migration for This Installation

## Approved Ownership Assumption

The current shared library is explicitly assigned to:

- GitHub login: `nicett`
- GitHub user id: `1000001`

This value was confirmed from the GitHub public user API for `nicett`.

Therefore, the existing shared storage is treated as `nicett`'s first account library.

## Migration Strategy

This installation does not import or copy rows.

Instead, it re-homes the existing shared physical storage into the target account directory:

1. create or update the account registry row for `github_user_id = 1000001`,
2. set `storage_key = 1000001`,
3. create `accounts/1000001/`,
4. move:
   - `startools.sqlite` -> `accounts/1000001/app.sqlite`
   - `startools-search.lancedb` -> `accounts/1000001/vectors`
5. mark bootstrap migration complete in controller metadata,
6. set `active_account_id` to the `nicett` account row if the user was previously signed in.

This avoids:

- duplicate storage,
- copy-time corruption risk,
- vector/index divergence,
- double disk usage.

## Why Move Instead of Copy

Move is the right default because the user explicitly wants the old shared library to become the default library for `nicett`.

Copy would leave:

- two physical copies of the same data,
- ambiguity about which one is authoritative,
- extra cleanup complexity.

## New Account Creation Flow

When a different GitHub account signs in after B-phase:

1. fetch GitHub user,
2. upsert controller `accounts` row by `github_user_id`,
3. assign `storage_key = github_user_id` if missing,
4. create `accounts/<storage_key>/app.sqlite` if it does not exist,
5. run schema migrations for the account database,
6. create `accounts/<storage_key>/vectors/` if it does not exist,
7. set `active_account_id`,
8. route future sync/search/task operations into that new account library only.

No old shared data is copied into that new account.

## Startup Behavior

## First Startup After B-Phase Upgrade

On first startup after the B-phase build:

1. open controller database or create it,
2. detect whether legacy shared storage exists,
3. detect whether bootstrap migration metadata already exists,
4. if legacy shared storage exists and bootstrap is incomplete:
   - ensure `nicett` account row exists with `github_user_id = 1000001`,
   - move legacy shared storage into `accounts/1000001/`,
   - persist bootstrap completion metadata,
5. continue normal startup.

If bootstrap migration fails:

- the app must not partially switch paths,
- it should keep legacy files untouched if the move did not complete,
- it should surface a blocking migration error instead of silently starting with an empty account library.

## Normal Startup After Bootstrap

After bootstrap is complete:

- the app should never reopen `startools.sqlite` or `startools-search.lancedb` as the active account library,
- account storage always resolves through the controller account registry.

## Failure Handling and Rollback

The migration must be fail-safe.

Required protections:

1. validate source paths exist before migration,
2. validate target account directory does not already contain a conflicting populated library,
3. move SQLite and vector store in one controlled migration step,
4. only mark migration complete after both moves succeed,
5. if one move fails, do not mark migration complete,
6. on next startup, detect incomplete migration and stop with a clear repair message rather than proceeding against mixed paths.

Recommended extra safeguard:

- create a timestamped backup folder marker or preflight manifest before the move so local repair is easier if the app crashes mid-migration.

## Storage Usage Reporting

After B-phase, settings storage telemetry should become per-account and physical.

For the active account:

- SQLite usage = size of `accounts/<storage_key>/app.sqlite`
- vector usage = size of `accounts/<storage_key>/vectors/`
- total usage = sum of the two

Optional later enhancement:

- also show controller database size separately as global app overhead

For B-phase itself, the user-facing value should answer:

- how much local storage this account currently uses

## Implications for Search and Tasks

Once account storage is physical:

- AI search no longer competes with another account's vectors in the same physical store,
- sync history retention naturally becomes per account because runs live in different databases,
- task history naturally becomes per account,
- vector over-fetch for cross-account contamination becomes less important, though compatibility logic can remain during transition.

## Schema and Code Changes

## Controller Database

Required changes:

- create a dedicated global controller database,
- move `app_settings` and `accounts` there,
- add `github_user_id`,
- add `storage_key`,
- add migration bookkeeping for legacy bootstrap completion.

## Account Database

Required changes:

- move current application tables into account-scoped database files,
- continue running migrations per account database,
- preserve existing table structure initially for compatibility.

## AppState

`AppState` should stop carrying a single always-global application DB path.

Instead, it should support:

- controller DB path,
- currently mounted account DB path if present,
- currently mounted vector DB path if present.

Supervisors and background workers must bind to the mounted account library, not to a fixed shared path.

## Testing

B-phase requires coverage for:

- bootstrap migration moves shared SQLite and vector storage into `accounts/1000001/`,
- bootstrap migration is idempotent and does not re-run after completion,
- new account sign-in creates a fresh isolated account library,
- switching accounts changes the mounted SQLite/vector paths,
- no active account leaves account storage unmounted,
- per-account storage usage reflects the mounted account library only,
- startup fails closed on partial bootstrap migration,
- `github_user_id` is used as the stable identity key even if `github_login` changes,
- `nicett` re-login after B-phase reuses the migrated `1000001` library instead of creating a second library.

## Rollout Plan

Recommended rollout order:

1. introduce controller database and account-registry fields (`github_user_id`, `storage_key`),
2. add account-storage path resolver,
3. implement bootstrap migration for `nicett -> 1000001`,
4. route runtime services through mounted account storage,
5. switch storage usage reporting to account-physical values,
6. add regression tests for bootstrapping, switching, and fresh-account creation.

## Open Decision Status

The following B-phase decisions are now explicit and approved:

- physical isolation means one SQLite file plus one vector store per account,
- stable account identity is `github_user_id`,
- the existing shared library becomes `nicett`'s default library,
- `nicett` maps to `github_user_id = 1000001`,
- old shared storage is moved, not copied,
- new accounts start with fresh isolated libraries,
- old shared storage is not retained as an active fallback runtime store after migration.

## Future Work After B-Phase

Possible follow-up work after B-phase stabilizes:

- account switcher UI,
- account-library delete/export/import flows,
- removing redundant `account_id` columns from account-local tables,
- physically deleting legacy compatibility vector ids on reindex,
- optional encryption of account libraries at rest.
