# Local Embedding Selector And Install Root Design

**Date:** 2026-04-27

**Goal**

Refine the local embedding model UX so users can only save installed models, switch to a single-select workflow, move local embedding runtime files under the installation root, and place account/storage actions at the bottom of Settings.

## Scope

This spec only changes local embedding model configuration, local embedding runtime file locations, and Settings page layout/interaction for those features.

Out of scope:

- Migrating controller/account/vector databases out of their current locations
- Changing remote embedding provider behavior
- Adding download progress UI
- Editing the runtime catalog schema beyond its filesystem location

## Requirements

### 1. Installed-first selection rule

- A local embedding model must be installed before it can become the active saved model.
- Users must not be able to save an uninstalled local model as the selected embedding model.
- Backend validation must continue to reject unsupported or non-catalog models even if the frontend blocks them.
- If settings already contain a local model that is no longer installed or no longer selectable, the UI must surface that state clearly and require the user to install/select a valid installed model before saving local mode again.

### 2. Single-model interaction model

- Settings must present local models as a single dropdown, not as multiple model cards with per-card select buttons.
- The dropdown represents the single active local embedding choice because only one local vector model can be used at a time.
- Installed and uninstalled models may both appear in the dropdown, but uninstalled models must not be directly saveable as the active model.
- The page must expose a separate explicit install action for the currently highlighted uninstalled model.
- The page must expose a delete action for the currently highlighted installed model.

### 3. Local embedding runtime storage root

- Local embedding runtime artifacts must move under the installation/project root in a dedicated folder:
  - `./startools-data/local-embedding-models.json`
  - `./startools-data/fastembed-cache`
- `./startools-data` is the local embedding runtime root for this feature set.
- The app must create these locations on demand when needed.
- This change applies only to local embedding catalog and FastEmbed cache files for this phase.
- Existing account-isolated SQLite/vector storage remains under the current app-data/account layout.

### 4. Settings page ordering

- `AI Settings` remains above account/storage controls.
- Local embedding selection/install controls stay within the AI settings area.
- `Account & Storage` must move to the bottom of the full Settings page.
- `Sign out` and `Purge account and storage` must both live in that bottom section.

## UX Design

### Local embedding section

When the embedding provider is local:

- Show a dropdown listing catalog models in catalog order.
- Each option label should include install state in text, for example:
  - `Multilingual E5 Small (Installed)`
  - `BGE M3 (Not installed)`
- The selected dropdown value is the current working local model choice for the form.
- If the chosen option is not installed:
  - show a clear warning that the model must be installed before it can be used
  - disable or block saving local settings until an installed model is selected
  - enable the install button
- If the chosen option is installed:
  - allow saving
  - disable the install button
  - enable the delete button

### Button behavior

- `Install model`
  - installs the currently chosen dropdown model
  - disabled when no dropdown model is selected or the selected model is already installed
- `Delete model`
  - deletes cache for the currently chosen dropdown model
  - disabled when the selected model is not installed
- `Save AI Settings`
  - in local mode, saves only when the chosen model is installed
  - in remote mode, retains existing behavior

### Existing invalid/stale states

- If persisted settings point at a local model that is still in catalog but not installed, the dropdown keeps that model selected, shows it as not installed, and blocks save until installation or a different installed model is chosen.
- If persisted settings point at a model no longer in the effective catalog, the dropdown falls back to the first catalog item for interaction, while the settings summary and readiness state still reflect that the persisted model is not ready until the user saves a valid replacement.

## Backend Design

### Runtime root resolution

Add a single backend helper to resolve the installation-root local embedding runtime directory.

Behavior:

- Resolve the executable or app root anchor already available to the Tauri process.
- Materialize `startools-data` under that root.
- Reuse this helper for:
  - runtime catalog path
  - FastEmbed cache path
  - local model installation/deletion/status checks

This avoids mixing local embedding runtime files with account-isolated storage paths.

### Catalog loading

- Move runtime catalog loading from `app_data/local-embedding-models.json` to `install_root/startools-data/local-embedding-models.json`.
- Preserve existing behavior:
  - auto-create when missing
  - validate and normalize
  - fallback to built-in defaults on invalid content

### Cache path resolution

- Move FastEmbed cache resolution from `vector_db_path` adjacency to `install_root/startools-data/fastembed-cache`.
- Installed-state checks, installs, deletes, and local readiness must all read from the same new root.

### Readiness and vector-store behavior

- `local_embedding_ready` continues to require:
  - local provider
  - supported FastEmbed model
  - model present in effective runtime catalog
  - installed cache exists under the new install-root cache path
- Vector store creation for local mode must use the new shared cache root rather than inferring cache location from vector DB path.
- Account-specific vector databases remain unchanged; only the model cache root changes.

## Frontend Design

### Settings component changes

- Replace the current multi-card local model panel with:
  - one dropdown
  - one install button
  - one delete button
  - one status/help block
- Reorder sections so `Account & Storage` is rendered after AI/local-embedding controls.
- Keep current i18n structure and add only the strings needed for:
  - installed / not installed option labels
  - install-before-select warning
  - install/delete button labels if current labels no longer fit

### Save behavior

- The form must derive the local `embedding_model` from the dropdown.
- If local mode is active and the chosen model is not installed, saving should be blocked in the UI.
- The existing backend save path remains the final authority.

## Testing

### Backend

- Catalog loader tests must cover the new runtime root path resolution.
- Local model manager tests must cover install/status/delete against `startools-data/fastembed-cache`.
- Command contract tests must verify `local_embedding_ready` uses the new shared cache root.
- Vector store factory tests must verify local mode resolves installed models from the shared install-root cache path instead of vector-path-adjacent cache.

### Frontend

- Settings tests must verify:
  - dropdown renders runtime-provided models
  - uninstalled model cannot be saved in local mode
  - install button targets selected dropdown model
  - delete button only works for installed selected model
  - account/storage section renders at the bottom
- App integration tests must verify the settings view still consumes backend-supplied local model payloads and no longer depends on card-based model actions.

## Risks And Mitigations

- Install-root writes may fail in locked-down install locations.
  - Mitigation: surface clear command errors instead of silently falling back elsewhere.
- Shared cache root means all accounts on the same installation reuse one local model cache.
  - This is intentional because model binaries are not account-specific.
- Existing users may have local models cached in the old location.
  - This phase does not migrate old cache automatically; old cache will simply no longer count as installed.

## Success Criteria

- Users cannot end up with a newly selected uninstalled local model saved as active.
- Local embedding runtime files are created under `./startools-data`.
- Settings uses a single dropdown-driven local model workflow.
- Sign-out and purge actions appear in the final bottom section of Settings.
