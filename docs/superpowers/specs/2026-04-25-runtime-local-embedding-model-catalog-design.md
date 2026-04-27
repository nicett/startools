# Runtime Local Embedding Model Catalog Design

## Goal

Replace the hardcoded local embedding model list with a runtime-editable JSON catalog that ships with the app, can be edited by end users, and still has a safe built-in fallback.

The target outcome is:

- users can add, remove, or relabel local embedding models without rebuilding the app
- the existing Settings install UI continues to work without knowing where the model list came from
- unsupported or malformed runtime config does not break the app
- install/delete/status checks remain restricted to models explicitly allowed by the resolved catalog

## Recommendation

Use `app_data/local-embedding-models.json` as the runtime catalog path, with a built-in default catalog embedded in the binary as the fallback.

At runtime:

1. If the JSON file does not exist, create it from the built-in default catalog.
2. If the JSON file exists and parses successfully, use it.
3. If the JSON file is unreadable or invalid, log the problem and fall back to the built-in catalog for that run.

This keeps the UX editable while avoiding startup failure from a bad file.

## File Location

The runtime catalog file will live under the application data directory, not the install directory.

Proposed path:

- `app_data/local-embedding-models.json`

Reasons:

- write permissions are more reliable than the install directory
- app upgrades are less likely to overwrite the file
- the location matches other per-machine runtime state

## Catalog Schema

The catalog is a JSON object with a top-level `models` array.

Each model entry contains:

- `id`: string, required
- `label`: string, required
- `recommended`: boolean, optional, default `false`

Example:

```json
{
  "models": [
    {
      "id": "intfloat/multilingual-e5-small",
      "label": "Multilingual E5 Small",
      "recommended": true
    },
    {
      "id": "BAAI/bge-m3",
      "label": "BGE M3",
      "recommended": false
    }
  ]
}
```

This intentionally stays small. We can add optional fields later, such as description or approximate size, without changing the basic flow.

## Validation Rules

The loader should validate aggressively and normalize lightly:

- trim `id` and `label`
- reject entries with empty `id`
- reject duplicate model `id` values after trimming
- keep `recommended` optional with default `false`
- if the full catalog is invalid, fall back to built-in defaults

Scope decision:

- this phase validates catalog shape, not whether a model is actually downloadable from upstream
- installation is still the point where upstream incompatibility surfaces

## Runtime Behavior

### First Run

If `local-embedding-models.json` is missing:

- write the built-in default catalog to disk
- continue using that catalog

### Healthy Catalog

If the file exists and validates:

- all local-model list APIs use the runtime file
- model install/delete/status logic only accepts IDs from this catalog

### Broken Catalog

If the file exists but cannot be read or parsed:

- do not fail the app
- log a warning with the file path and reason
- use the built-in default catalog for that run

This means a broken file degrades the catalog source, not the whole feature.

## Backend Changes

### New Catalog Loader

Add a small backend module responsible for:

- resolving the app-data catalog path
- reading the runtime JSON
- creating the file from defaults if missing
- validating and returning the effective catalog

This module becomes the single source of truth for “which local models are allowed”.

### Replace Hardcoded Catalog Reads

Current code paths that derive supported local models from static arrays should switch to the resolved catalog:

- local model listing
- install permission checks
- delete permission checks
- local embedding readiness checks
- local vector store creation guardrails

### Keep Existing Cache/Install Logic

The current cache layout, install flow, and readiness detection stay intact. Only the source of allowed model metadata changes.

## Frontend Changes

No architecture change is needed on the frontend.

The frontend should continue to:

- call the existing local-model list API
- render whatever models the backend returns
- call install/delete using returned model IDs

This keeps the runtime-config feature backend-driven and avoids duplicating config parsing rules in the UI.

## Error Handling

Expected error classes:

- missing file: auto-create from defaults
- invalid JSON: log and fall back
- duplicate IDs: log and fall back
- empty model IDs: log and fall back
- install/delete request for unknown ID: reject as config error

User-facing behavior:

- Settings still renders a model list
- if the runtime file is bad, the user sees the default catalog rather than a broken screen

## Testing

Required test coverage:

- catalog file is created from defaults when missing
- valid runtime catalog overrides built-in defaults
- invalid runtime catalog falls back to built-in defaults
- duplicate IDs fall back to built-in defaults
- local install/delete accepts runtime-declared model IDs only
- Settings API and local-model API return runtime catalog entries

Frontend tests should stay mostly unchanged, except where they assume a fixed built-in set in fixtures.

## Migration and Compatibility

This is additive and low-risk:

- existing installed model caches remain valid because cache keys still use `model_id`
- existing saved settings remain valid if the selected model still exists in the effective catalog

Open compatibility decision for implementation:

- if saved settings reference a local model that no longer exists in the runtime catalog, treat it as not-ready and not-installable rather than silently rewriting settings

That preserves user data and avoids hidden mutation.

## Out of Scope

This phase does not add:

- a settings-page JSON editor
- model download progress reporting improvements
- remote catalog fetch from the internet
- upstream validation of every configured model before display

## Implementation Shape

Recommended implementation order:

1. Add catalog loader with built-in defaults and runtime file creation.
2. Switch backend supported-model resolution to the catalog loader.
3. Add backend tests for runtime override and fallback behavior.
4. Adjust command payload tests and local-model command tests.
5. Run frontend regression to confirm UI remains data-driven.

## Spec Self-Review

Checked:

- no placeholder sections remain
- fallback behavior is consistent across missing and invalid file cases
- scope stays limited to runtime catalog loading, not a broader model-management UI
- ambiguity around removed saved models is explicitly called out and biased toward non-destructive behavior
