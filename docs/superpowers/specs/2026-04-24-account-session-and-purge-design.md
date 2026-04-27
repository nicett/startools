# Account Session And Purge Design

Date: 2026-04-24

## Scope

This spec defines the next account-management increment after B-phase physical isolation.

Included:
- Keep the current login behavior based on `github_user_id`
- Support `sign out` without deleting account storage
- Support `purge and sign out` for the current account
- Surface the destructive action in Settings with typed confirmation

Explicitly excluded:
- Multi-account switching
- Background import/export
- Partial storage cleanup

## Goals

- Preserve per-account SQLite and vector data across normal sign-out
- Let the user fully remove the current account only through an explicit destructive flow
- Avoid accidental re-analysis and wasted token usage
- Keep the runtime state consistent after sign-out or purge

## User Experience

### Normal Sign-Out

Entry points:
- Top GitHub status area keeps `Sign out`

Behavior:
- Sign-out clears the active session only
- Local account storage remains on disk
- Re-signing into the same GitHub account reuses the existing account library

Success message:
- Chinese: `已退出登录，当前账号本地数据已保留。`
- English: `Signed out. Local data for this account was kept.`

### Purge And Sign-Out

Entry point:
- Settings page adds an `Account and Storage` section
- The section is visible when a GitHub account is currently active
- The destructive action is rendered inline in the section, not hidden in an overflow menu

Displayed content:
- Current GitHub login
- Current account storage usage
- A warning that purge deletes the current account's local SQLite database, vector store, controller account record, and current session

Confirmation UX:
- User clicks `Purge and Sign out`
- An inline confirmation area expands in-place
- The user must type an exact confirmation word before the destructive button becomes enabled
- Locale rule:
  - `zh-CN`: required text is `确认`
  - `en`: required text is `CONFIRM`
- Exact-match only; trimming is allowed, fuzzy matching is not

Success message:
- Chinese: `已清理当前账号本地数据并退出登录。`
- English: `Purged local data for the current account and signed out.`

## Runtime Behavior

### Sign-Out Command

New backend command:
- `sign_out_current_account`

Behavior:
1. Read current active account from controller state
2. Clear controller `app_settings.github_token`
3. Clear controller `app_settings.active_account_id`
4. Unmount `AppState.mounted_account`
5. Return an unauthenticated session payload to refresh frontend state

Data retained:
- `accounts/<github_user_id>/app.sqlite`
- `accounts/<github_user_id>/vectors/`
- Controller `accounts` row for that GitHub account

### Purge-And-Sign-Out Command

New backend command:
- `purge_current_account_and_sign_out`

Behavior:
1. Resolve the active account from controller state
2. Reject the operation if the mounted account has an active sync run or running repository tasks
3. Delete the full account directory `accounts/<github_user_id>/`
4. Delete the matching controller `accounts` row
5. Clear controller `app_settings.github_token`
6. Clear controller `app_settings.active_account_id`
7. Unmount `AppState.mounted_account`
8. Return an unauthenticated session payload to refresh frontend state

Deletion boundary:
- Delete the entire account directory, not selective files
- Delete only the current account's controller row
- Do not touch other accounts or their storage

### Active Work Protection

`purge_current_account_and_sign_out` must fail if either condition is true:
- The current account has a running sync
- The current account has any running repository task

Failure copy should tell the user to wait for tasks to finish before purging.

This phase does not implement forced cancellation.

## Frontend Structure

### Settings Page

Add an `Account and Storage` section with:
- Current GitHub login
- Current account storage usage summary
- Short explanatory copy about sign-out vs purge
- Inline destructive confirmation panel

The destructive panel includes:
- Warning text
- Locale-specific confirmation hint
- Confirmation input
- Disabled destructive button until the confirmation text matches

### Top Status Area

Keep `Sign out` as the quick session action.

Do not add:
- Account switcher
- Account list
- Per-account management table

## Data Model And Storage

No new physical storage layout is required.

Reuse existing B-phase structure:
- `controller.sqlite`
- `accounts/<github_user_id>/app.sqlite`
- `accounts/<github_user_id>/vectors/`

No schema change is required unless a helper query is added for active work detection.

## Error Handling

### Sign-Out

If session cleanup fails:
- Return a command error
- Keep the existing mounted state unchanged

### Purge-And-Sign-Out

Operation order is strict to avoid half-deleted state:
1. Validate active account and active-work guard
2. Delete physical account directory
3. Delete controller account row
4. Clear controller session fields
5. Unmount runtime account state

If physical deletion fails:
- Abort immediately
- Do not delete the controller account row
- Do not clear session state

If controller cleanup fails after physical deletion:
- Return an error
- This leaves the account row stale but recoverable
- Implementation should prefer a single controller transaction for row delete + session clear to minimize this risk

## Testing

Backend tests:
- Sign-out clears session and unmounts current account without deleting account storage
- Re-login to the same account remounts the same storage directory
- Purge rejects when sync is running
- Purge rejects when repository tasks are running
- Purge deletes current account directory and controller row
- Purge does not affect another account's directory or controller row

Frontend tests:
- Settings shows `Account and Storage` only when an account is active
- Locale-specific confirmation text is rendered correctly
- Purge button stays disabled until the exact confirmation word is entered
- Successful sign-out shows the non-destructive success message
- Successful purge shows the destructive success message

## Implementation Notes

- Keep the feature narrowly scoped to the current active account
- Do not reuse generic settings save flows for destructive account actions
- Prefer dedicated Tauri commands for sign-out and purge
- Keep existing account reuse behavior unchanged: same `github_user_id` reuses the same physical library
