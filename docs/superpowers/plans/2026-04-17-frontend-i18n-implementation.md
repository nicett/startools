# Frontend I18n Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add release-grade Simplified Chinese and English localization to the desktop UI, with `zh-*` system locales mapped to Simplified Chinese and all other locales mapped to English.

**Architecture:** Add a small `react-i18next` setup in the frontend with explicit locale normalization, browser/localStorage locale detection, and shared translation resources. Thread translation through the existing React components, keep locale persistence entirely in the frontend for now, and localize the GitHub OAuth callback HTML on the Rust side with the same `zh-* => zh-CN` rule.

**Tech Stack:** React 19, Vite, TypeScript, `react-i18next`, `i18next`, Vitest, Rust/Tauri

---

### Task 1: Add Locale Resolution and Translation Resources

**Files:**
- Create: `frontend/src/i18n/locale.ts`
- Create: `frontend/src/i18n/resources.ts`
- Create: `frontend/src/__tests__/locale.test.ts`
- Modify: `frontend/package.json`

- [ ] **Step 1: Write the failing locale tests**

```ts
import { describe, expect, it } from "vitest";
import { detectPreferredLocale, normalizeLocale } from "../i18n/locale";

describe("normalizeLocale", () => {
  it("maps zh variants to zh-CN", () => {
    expect(normalizeLocale("zh-TW")).toBe("zh-CN");
    expect(normalizeLocale("zh-HK")).toBe("zh-CN");
  });

  it("maps non-zh locales to english", () => {
    expect(normalizeLocale("en-US")).toBe("en");
    expect(normalizeLocale("ja-JP")).toBe("en");
  });
});

describe("detectPreferredLocale", () => {
  it("prefers saved locale over navigator language", () => {
    window.localStorage.setItem("startools.locale", "en");
    expect(detectPreferredLocale("zh-CN")).toBe("en");
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `npm exec -- vitest run src/__tests__/locale.test.ts`  
Expected: FAIL because `frontend/src/i18n/locale.ts` does not exist yet

- [ ] **Step 3: Add dependencies and minimal locale implementation**

```json
{
  "dependencies": {
    "i18next": "^26.0.5",
    "react-i18next": "^17.0.4"
  }
}
```

```ts
export type AppLocale = "zh-CN" | "en";

const STORAGE_KEY = "startools.locale";

export function normalizeLocale(input?: string | null): AppLocale {
  return input?.toLowerCase().startsWith("zh") ? "zh-CN" : "en";
}

export function detectPreferredLocale(navigatorLanguage?: string): AppLocale {
  const saved = typeof window !== "undefined" ? window.localStorage.getItem(STORAGE_KEY) : null;
  return normalizeLocale(saved ?? navigatorLanguage ?? "en");
}

export function persistLocale(locale: AppLocale) {
  if (typeof window !== "undefined") {
    window.localStorage.setItem(STORAGE_KEY, locale);
  }
}
```

- [ ] **Step 4: Add translation resource skeleton**

```ts
export const resources = {
  en: { translation: { app: { title: "StarTools" } } },
  "zh-CN": { translation: { app: { title: "StarTools" } } },
} as const;
```

- [ ] **Step 5: Run test to verify it passes**

Run: `npm exec -- vitest run src/__tests__/locale.test.ts`  
Expected: PASS

### Task 2: Initialize `react-i18next`

**Files:**
- Create: `frontend/src/i18n/index.ts`
- Modify: `frontend/src/main.tsx`
- Test: `frontend/src/__tests__/locale.test.ts`

- [ ] **Step 1: Write the failing i18n initialization test**

```ts
import { expect, test } from "vitest";
import i18n from "../i18n";

test("initializes i18n with supported locale", () => {
  expect(["en", "zh-CN"]).toContain(i18n.language);
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `npm exec -- vitest run src/__tests__/locale.test.ts`  
Expected: FAIL because `frontend/src/i18n/index.ts` does not exist yet

- [ ] **Step 3: Add minimal i18n bootstrap**

```ts
import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import { detectPreferredLocale } from "./locale";
import { resources } from "./resources";

i18n.use(initReactI18next).init({
  resources,
  lng: detectPreferredLocale(typeof navigator !== "undefined" ? navigator.language : "en"),
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

export default i18n;
```

```ts
import "./i18n";
```

- [ ] **Step 4: Run test to verify it passes**

Run: `npm exec -- vitest run src/__tests__/locale.test.ts`  
Expected: PASS

### Task 3: Localize Shared UI Components

**Files:**
- Modify: `frontend/src/components/SearchBox.tsx`
- Modify: `frontend/src/components/ProgressPanel.tsx`
- Modify: `frontend/src/components/SearchResults.tsx`
- Modify: `frontend/src/components/CollectionGallery.tsx`
- Modify: `frontend/src/components/CollectionCard.tsx`
- Modify: `frontend/src/__tests__/progress-panel.test.tsx`
- Modify: `frontend/src/__tests__/search-results.test.tsx`
- Modify: `frontend/src/__tests__/collection-gallery.test.tsx`

- [ ] **Step 1: Write the failing component assertions**

```ts
expect(screen.getByText("阶段")).toBeInTheDocument();
expect(screen.getByText("暂无语义搜索结果。")).toBeInTheDocument();
expect(screen.getByText("尚无 AI 合集")).toBeInTheDocument();
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `npm exec -- vitest run src/__tests__/progress-panel.test.tsx src/__tests__/search-results.test.tsx src/__tests__/collection-gallery.test.tsx`  
Expected: FAIL because components still render hard-coded English

- [ ] **Step 3: Replace visible strings with translation keys**

```tsx
const { t } = useTranslation();
<dt>{t("progress.stage")}</dt>
<p>{t("search.empty")}</p>
<h2>{isAnalyzing ? t("collections.generatingTitle") : t("collections.emptyTitle")}</h2>
```

- [ ] **Step 4: Add matching `en` and `zh-CN` messages**

```ts
progress: {
  stage: "Stage",
  starredRepos: "Starred repos",
}
```

```ts
progress: {
  stage: "阶段",
  starredRepos: "已标星仓库",
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `npm exec -- vitest run src/__tests__/progress-panel.test.tsx src/__tests__/search-results.test.tsx src/__tests__/collection-gallery.test.tsx`  
Expected: PASS

### Task 4: Localize App Shell and Settings, Add Locale Switcher

**Files:**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/App.test.tsx`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] **Step 1: Write the failing shell/settings tests**

```ts
expect(screen.getByText("GitHub Star AI 管理器")).toBeInTheDocument();
expect(screen.getByRole("button", { name: "连接 GitHub" })).toBeInTheDocument();
expect(screen.getByRole("button", { name: "English" })).toBeInTheDocument();
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `npm exec -- vitest run src/App.test.tsx src/__tests__/settings-page.test.tsx`  
Expected: FAIL because the app shell and settings still render English literals and no locale switcher

- [ ] **Step 3: Thread `useTranslation()` through App and Settings**

```tsx
const { t, i18n } = useTranslation();
const [locale, setLocale] = useState<AppLocale>(() => detectPreferredLocale(...));
```

```tsx
<button onClick={() => changeLocale("zh-CN")}>简中</button>
<button onClick={() => changeLocale("en")}>English</button>
```

- [ ] **Step 4: Persist locale choice**

```ts
function changeLocale(nextLocale: AppLocale) {
  persistLocale(nextLocale);
  void i18n.changeLanguage(nextLocale);
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `npm exec -- vitest run src/App.test.tsx src/__tests__/settings-page.test.tsx`  
Expected: PASS

### Task 5: Localize OAuth Callback HTML

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Create: `src-tauri/tests/oauth_callback_locale_tests.rs`

- [ ] **Step 1: Write the failing Rust locale tests**

```rust
#[test]
fn zh_callback_page_uses_simplified_chinese() {
    let html = github_callback_html(true, Some("zh-HK,zh;q=0.9"));
    assert!(html.contains("GitHub 登录完成"));
}

#[test]
fn non_zh_callback_page_uses_english() {
    let html = github_callback_html(false, Some("en-US,en;q=0.8"));
    assert!(html.contains("GitHub login failed"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml oauth_callback_locale --test oauth_callback_locale_tests`  
Expected: FAIL because callback locale helpers do not exist yet

- [ ] **Step 3: Implement minimal callback locale selection**

```rust
fn callback_locale(accept_language: Option<&str>) -> &'static str {
    if accept_language.unwrap_or_default().to_ascii_lowercase().contains("zh") {
        "zh-CN"
    } else {
        "en"
    }
}
```

```rust
fn github_callback_html(success: bool, accept_language: Option<&str>) -> &'static str {
    match (success, callback_locale(accept_language)) {
        (true, "zh-CN") => "<html>...</html>",
        (false, "zh-CN") => "<html>...</html>",
        (true, _) => "<html>...</html>",
        (false, _) => "<html>...</html>",
    }
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --manifest-path src-tauri/Cargo.toml oauth_callback_locale --test oauth_callback_locale_tests`  
Expected: PASS

### Task 6: Full Verification

**Files:**
- Modify: `frontend/index.html`
- Test: `frontend/src/__tests__/locale.test.ts`
- Test: `frontend/src/App.test.tsx`
- Test: `frontend/src/__tests__/settings-page.test.tsx`
- Test: `src-tauri/tests/oauth_callback_locale_tests.rs`

- [ ] **Step 1: Set HTML language default**

```html
<html lang="en">
```

- [ ] **Step 2: Run full frontend tests**

Run: `npm run frontend:test`  
Expected: PASS

- [ ] **Step 3: Run Rust tests**

Run: `npm run tauri:test`  
Expected: PASS

- [ ] **Step 4: Run build and smoke verification**

Run: `npm run frontend:build`  
Expected: PASS

Run: `npm run smoke`  
Expected: PASS
