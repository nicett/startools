# Third-Party Software

StarTools is distributed under the MIT License, but its binaries include or link to third-party
software under additional open source licenses.

Rust dependency license expressions and source registries are checked from `src-tauri/Cargo.lock`
with the policy in `deny.toml`:

```powershell
cargo deny --manifest-path src-tauri/Cargo.toml check licenses sources
```

Frontend dependency versions are recorded in `frontend/package-lock.json`. Package-specific
copyright notices and license texts remain available in each installed package and its upstream
source repository. Tauri desktop bundles also rely on operating-system WebView and GUI components,
which are distributed under their respective platform and upstream terms.

The automated policy is a compatibility gate, not a replacement for upstream notices. When adding
or updating a dependency, contributors must preserve any attribution or redistribution files that
the dependency's license requires and must not weaken `deny.toml` without documenting the reason in
the pull request.
