# Project Icon Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the selected StarTools icon to the project and wire it into Tauri and README surfaces.

**Architecture:** Keep the selected generated PNG as the source asset, use the Tauri CLI to generate desktop icon variants, reference the generated icons from Tauri configuration, and show the icon in both README files.

**Tech Stack:** Tauri CLI icon generator, PNG, ICO, ICNS, Markdown.

---

### Task 1: Generate Icon Assets

**Files:**
- Create/modify files under `src-tauri/icons/`

- [x] Copy the selected first generated image to `src-tauri/icons/app-icon-source.png`.
- [x] Run Tauri icon generation into `src-tauri/icons/`.
- [x] Remove generated Android/iOS mobile icon directories because the project is desktop-only.
- [x] Add `src-tauri/icons/app-icon-desktop-source.png` as the transparent desktop/taskbar source.
- [x] Regenerate Tauri desktop assets from the transparent source.

### Task 2: Wire Icon Into App and Docs

**Files:**
- Modify: `src-tauri/tauri.conf.json`
- Modify: `README.md`
- Modify: `README.zh-CN.md`

- [x] Reference generated desktop icon assets in Tauri config.
- [x] Add the icon preview to the English README.
- [x] Add the icon preview to the Chinese README.
- [x] Keep README previews on the full brand source while desktop icons use transparent assets.

### Task 3: Verify and Commit

- [x] Run `npm run build`.
- [x] Run `git diff --check`.
- [x] Commit the icon assets and documentation.
