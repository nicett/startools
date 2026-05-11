# Project Icon Design

## Goal

Give StarTools a recognizable project icon for the desktop app, installer, README, and future GitHub release assets.

## Direction

Use the first generated concept selected by the user: a golden star with a small cyan node network on a dark rounded-square background.

The star communicates GitHub Stars. The connected nodes communicate AI analysis, repository relationships, and semantic search. The dark app-icon background keeps the asset readable on Windows and GitHub surfaces.

## Assets

The selected source image is stored as:

```text
src-tauri/icons/app-icon-source.png
```

Tauri-generated desktop assets are stored in:

```text
src-tauri/icons/
```

Generated Android and iOS mobile assets were intentionally removed because StarTools is currently packaged as a desktop app.

## Verification

The Tauri release build must continue to produce the Windows NSIS installer after replacing the icon assets.
