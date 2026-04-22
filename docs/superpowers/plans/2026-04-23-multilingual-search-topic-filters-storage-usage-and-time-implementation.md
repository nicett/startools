# Multilingual Search, Topic Filters, Storage Usage, and Time Handling Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement locale-aware multilingual AI search, intent-first topic filters, settings storage usage metrics, and local-time rendering backed by Unix timestamp payloads for internal system events.

**Architecture:** Keep repository search centered in `src-tauri/src/search/ai_finder.rs`, but expand its contract so the frontend passes locale and the backend can choose a primary search path, run enhancement only when needed, and merge results instead of replacing them. Add a small frontend filter-model layer for intent bundles and a shared formatting layer for bytes and timestamps, while settings telemetry is computed on demand from `AppState` paths rather than persisted in `app_settings`.

**Tech Stack:** Tauri 2, Rust, Tokio, SQLx SQLite, React 19, TypeScript, Vitest, React Testing Library, Cargo tests.

---

## Scope Check

The approved spec spans three connected streams:

1. multilingual AI search behavior,
2. browse filter interaction,
3. system-status presentation for storage and time.

They touch different files, but they converge in shared payload contracts and shared UI primitives. Shipping them under one plan is reasonable as long as each task remains independently testable and leaves the app working.

## File Structure

### Rust Backend

- Modify `src-tauri/src/search/ai_finder.rs`
  - Add locale-aware primary path selection, input language hints, merged ranking, and enhancement metadata.
- Modify `src-tauri/src/commands.rs`
  - Expand settings payload, AI finder input/payload contracts, and time payload fields.
- Modify `src-tauri/src/storage/settings.rs`
  - Keep persisted settings unchanged while exposing computed storage usage from a command-level wrapper.
- Modify `src-tauri/src/app_state.rs`
  - Reuse `vector_db_path` as the source of vector storage measurement.
- Modify `src-tauri/src/storage/tasks.rs`
  - Return Unix timestamp payload values for task center items.
- Modify `src-tauri/src/storage/sync_runs.rs`
  - Return Unix timestamp payload values for sync center runs.
- Modify `src-tauri/src/storage/repositories.rs`
  - Return Unix timestamp payload for `last_synced_at` if the dashboard and settings summary need it.
- Modify `src-tauri/src/storage/migrations.rs`
  - Add integer timestamp columns for app-owned event tables and backfill from existing text values.
- Create `src-tauri/src/system/storage_usage.rs`
  - Compute SQLite and vector DB sizes.
- Modify `src-tauri/src/system/mod.rs`
  - Export storage usage helpers if a system module barrel already exists or add a new one.

### Rust Tests

- Modify `src-tauri/tests/ai_finder_tests.rs`
  - Cover locale-driven primary path selection, input-language override, weak-result enhancement, and merged ranking.
- Modify `src-tauri/tests/command_contract_tests.rs`
  - Cover expanded settings payload and Unix timestamp contracts.
- Create `src-tauri/tests/storage_usage_tests.rs`
  - Cover SQLite file size, recursive vector directory size, and partial failures.
- Modify `src-tauri/tests/sync_runs_tests.rs`
  - Cover Unix timestamp payload serialization for sync runs.
- Modify `src-tauri/tests/task_center_tests.rs`
  - Cover Unix timestamp payload serialization for task center rows.

### Frontend

- Modify `frontend/src/types.ts`
  - Add AI finder locale input, merged-search metadata, storage usage payload, and Unix timestamp fields for sync/task/dashboard payloads.
- Modify `frontend/src/lib/api.ts`
  - Pass expanded AI finder input and consume updated settings payload.
- Create `frontend/src/lib/formatters.ts`
  - Centralize byte formatting and local-time formatting.
- Modify `frontend/src/components/AiFinderPanel.tsx`
  - Send locale with the query and show the enhancement note only when used.
- Modify `frontend/src/components/RepositoryBrowser.tsx`
  - Model intent bundles and selected intent chips.
- Modify `frontend/src/components/RepositoryFilters.tsx`
  - Render intent-first recommendations and assisted topic search with hit counts.
- Modify `frontend/src/components/SettingsPage.tsx`
  - Add a storage usage section.
- Modify `frontend/src/components/SyncCenter.tsx`
  - Format timestamps through the shared formatter.
- Modify `frontend/src/components/TaskCenterPage.tsx`
  - Format timestamps through the shared formatter.
- Modify `frontend/src/components/WorkspaceToolbarStatus.tsx`
  - Consume Unix timestamp payloads for `last_synced_at`.
- Modify `frontend/src/i18n/resources.ts`
  - Add strings for storage usage, intent chips, assisted topic counts, and search enhancement notes.

### Frontend Tests

- Modify `frontend/src/__tests__/ai-finder.test.tsx`
  - Cover locale being passed and enhancement notes being conditional.
- Modify `frontend/src/components/RepositoryBrowser.test.tsx`
  - Cover intent recommendations and Chinese-assisted topic suggestions.
- Modify `frontend/src/__tests__/settings-page.test.tsx`
  - Cover storage usage rendering and missing/unavailable states.
- Modify `frontend/src/__tests__/sync-center.test.tsx`
  - Cover local-time formatting from Unix timestamps.
- Modify `frontend/src/__tests__/task-center-page.test.tsx`
  - Cover local-time formatting from Unix timestamps.
- Modify `frontend/src/App.test.tsx`
  - Cover updated payload contracts where necessary.

---

### Task 1: Make AI Finder Locale-Aware and Merge Enhancement Results

**Files:**
- Modify: `src-tauri/src/search/ai_finder.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/ai_finder_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing backend tests for locale-aware primary path and merged enhancement**

Append tests like these to `src-tauri/tests/ai_finder_tests.rs`:

```rust
#[tokio::test]
async fn chinese_locale_uses_chinese_query_as_primary_path_before_expansion() {
    let db = seeded_ai_finder_db().await;
    let store = StubVectorStore::from_hits(vec![
        ("桌面 应用".to_string(), vec![hit(1, 0.93)]),
        ("desktop application".to_string(), vec![hit(2, 0.89)]),
    ]);

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "桌面应用".to_string(),
            locale: Some("zh-CN".to_string()),
            clarification_answer: None,
        },
        Some(&store),
    )
    .await
    .unwrap();

    assert_eq!(payload.primary_path_locale.as_deref(), Some("zh-CN"));
    assert_eq!(payload.query_expansion_used, false);
    assert_eq!(payload.candidates.first().map(|item| item.id), Some(1));
}

#[tokio::test]
async fn weak_primary_results_merge_with_cross_language_enhancement_instead_of_replacing() {
    let db = seeded_ai_finder_db().await;
    let store = StubVectorStore::from_hits(vec![
        ("无框�?桌面 组件".to_string(), vec![hit(1, 0.41)]),
        ("framework agnostic desktop components".to_string(), vec![hit(2, 0.88), hit(1, 0.44)]),
    ]);

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "无框架桌面组�?.to_string(),
            locale: Some("zh-CN".to_string()),
            clarification_answer: None,
        },
        Some(&store),
    )
    .await
    .unwrap();

    assert!(payload.query_expansion_used);
    assert_eq!(
        payload.expanded_query.as_deref(),
        Some("framework agnostic desktop components")
    );
    assert_eq!(payload.candidates.len(), 2);
    assert_eq!(payload.candidates[0].id, 2);
    assert!(payload.candidates.iter().any(|item| item.id == 1));
}
```

- [ ] **Step 2: Run the targeted backend tests and verify failure**

Run:

```powershell
cd src-tauri
$env:CARGO_TARGET_DIR='target-tests'
cargo test --test ai_finder_tests --test command_contract_tests
```

Expected: FAIL because `AiFinderInput` does not yet expose `locale`, `AiFinderPayload` does not expose primary-path metadata, and the current implementation replaces candidates instead of merging them.

- [ ] **Step 3: Expand the AI finder contract in Rust**

Update `src-tauri/src/search/ai_finder.rs` and `src-tauri/src/commands.rs` so the input/payloads look like this:

```rust
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderInput {
    pub query: String,
    pub locale: Option<String>,
    #[serde(alias = "clarificationAnswer")]
    pub clarification_answer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderPayload {
    pub search_mode: String,
    pub candidates: Vec<AiFinderCandidatePayload>,
    #[serde(default)]
    pub query_expansion_used: bool,
    #[serde(default)]
    pub expanded_query: Option<String>,
    #[serde(default)]
    pub primary_path_locale: Option<String>,
}
```

Add search-path selection and merged ranking helpers in `src-tauri/src/search/ai_finder.rs`:

```rust
fn effective_primary_locale(query: &str, locale: Option<&str>) -> &'static str {
    if contains_cjk(query) {
        return "zh-CN";
    }

    match locale {
        Some(value) if value.eq_ignore_ascii_case("zh-CN") => "zh-CN",
        _ => "en",
    }
}

fn merge_ranked_candidates(
    primary: Vec<AiFinderCandidatePayload>,
    enhancement: Vec<AiFinderCandidatePayload>,
) -> Vec<AiFinderCandidatePayload> {
    let mut by_id = BTreeMap::<i64, AiFinderCandidatePayload>::new();

    for candidate in primary {
        by_id.insert(candidate.id, candidate);
    }

    for candidate in enhancement {
        by_id
            .entry(candidate.id)
            .and_modify(|existing| {
                if candidate.score > existing.score {
                    existing.score = candidate.score;
                    existing.primary_reason = candidate.primary_reason.clone();
                    existing.reason_groups = candidate.reason_groups.clone();
                }
            })
            .or_insert(candidate);
    }

    let mut merged = by_id.into_values().collect::<Vec<_>>();
    merged.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.full_name.cmp(&right.full_name))
    });
    merged
}
```

Then change the search flow:

```rust
let primary_locale = effective_primary_locale(query, input.locale.as_deref());
let mut candidates = rank_candidates(&rows, query, &semantic_matches);

if should_try_query_expansion(query, &candidates) {
    if let Some(expansion) = expansion_for_query(query, primary_locale) {
        let fallback_matches = if let Some(vector_store) = vector_store {
            load_semantic_matches(&rows, vector_store, &expansion).await?
        } else {
            HashMap::new()
        };
        let fallback_candidates = rank_candidates(&rows, &expansion, &fallback_matches);
        if !fallback_candidates.is_empty() {
            query_expansion_used = true;
            expanded_query = Some(expansion);
            candidates = merge_ranked_candidates(candidates, fallback_candidates);
        }
    }
}

Ok(AiFinderPayload {
    search_mode: search_mode.to_string(),
    candidates,
    query_expansion_used,
    expanded_query,
    primary_path_locale: Some(primary_locale.to_string()),
})
```

- [ ] **Step 4: Update contract coverage**

Add a serialization check in `src-tauri/tests/command_contract_tests.rs`:

```rust
#[test]
fn ai_finder_payload_serializes_primary_locale_and_expansion_metadata() {
    let payload = AiFinderPayload {
        search_mode: "semantic".to_string(),
        candidates: vec![],
        query_expansion_used: true,
        expanded_query: Some("framework agnostic desktop components".to_string()),
        primary_path_locale: Some("zh-CN".to_string()),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["query_expansion_used"], true);
    assert_eq!(json["expanded_query"], "framework agnostic desktop components");
    assert_eq!(json["primary_path_locale"], "zh-CN");
}
```

- [ ] **Step 5: Re-run backend tests**

Run:

```powershell
cd src-tauri
$env:CARGO_TARGET_DIR='target-tests'
cargo test --test ai_finder_tests --test command_contract_tests
```

Expected: PASS for the new locale-aware AI finder coverage.

- [ ] **Step 6: Commit**

Run:

```powershell
git add src-tauri/src/search/ai_finder.rs src-tauri/src/commands.rs src-tauri/tests/ai_finder_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add locale-aware multilingual ai finder"
```

### Task 2: Pass Locale Through the Frontend and Keep Search Messaging Minimal

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/components/AiFinderPanel.tsx`
- Modify: `frontend/src/__tests__/ai-finder.test.tsx`

- [ ] **Step 1: Write the failing frontend test**

Add a test like this to `frontend/src/__tests__/ai-finder.test.tsx`:

```tsx
test("submits the active locale and only shows enhancement note when fallback runs", async () => {
  await i18n.changeLanguage("zh-CN");
  const user = userEvent.setup();
  const runFinder = vi.fn().mockResolvedValue({
    search_mode: "semantic",
    candidates: [],
    query_expansion_used: true,
    expanded_query: "framework agnostic desktop components",
    primary_path_locale: "zh-CN",
  });

  render(
    <AiFinderPanel
      embeddingConfigured
      isRuntimeAvailable
      repositoryCount={12}
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
    />,
  );

  await user.type(screen.getByRole("textbox", { name: "�?AI 搜索仓库" }), "无框架桌面组�?);
  await user.click(screen.getByRole("button", { name: "开始搜�? }));

  expect(runFinder).toHaveBeenCalledWith({
    query: "无框架桌面组�?,
    locale: "zh-CN",
  });
  expect(screen.getByText("已使用跨语言扩展提升召回�?)).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the frontend test and verify failure**

Run:

```powershell
cd frontend
npm test -- --run src/__tests__/ai-finder.test.tsx
```

Expected: FAIL because `AiFinderInput` does not yet contain `locale` and `AiFinderPanel` only submits `{ query }`.

- [ ] **Step 3: Update frontend input types and submission**

In `frontend/src/types.ts`, change the AI finder types to:

```ts
export interface AiFinderInput {
  query: string;
  locale?: string;
}

export interface AiFinderPayload {
  search_mode: string;
  candidates: AiFinderCandidate[];
  query_expansion_used?: boolean;
  expanded_query?: string | null;
  primary_path_locale?: string | null;
}
```

In `frontend/src/components/AiFinderPanel.tsx`, submit the locale:

```tsx
const { t, i18n } = useTranslation();

const payload = await onRunFinder({
  query: trimmedQuery,
  locale: i18n.language,
});
```

Keep the user-facing note minimal:

```tsx
{queryExpansionUsed ? (
  <p className="rounded-md border bg-muted/30 px-3 py-2 text-sm text-muted-foreground">
    {t("finder.fallbackExpansionUsed")}
  </p>
) : null}
```

- [ ] **Step 4: Re-run the frontend AI finder test**

Run:

```powershell
cd frontend
npm test -- --run src/__tests__/ai-finder.test.tsx
```

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```powershell
git add frontend/src/types.ts frontend/src/lib/api.ts frontend/src/components/AiFinderPanel.tsx frontend/src/__tests__/ai-finder.test.tsx
git commit -m "feat: pass locale through ai finder requests"
```

### Task 3: Replace Topic Guessing With Intent-First Filters and Assisted Topic Lookup

**Files:**
- Modify: `frontend/src/components/RepositoryBrowser.tsx`
- Modify: `frontend/src/components/RepositoryFilters.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/components/RepositoryBrowser.test.tsx`

- [ ] **Step 1: Write the failing filter tests**

Add tests like these to `frontend/src/components/RepositoryBrowser.test.tsx`:

```tsx
test("renders intent recommendations before any topic text is entered", async () => {
  await i18n.changeLanguage("zh-CN");
  render(<RepositoryBrowser repositories={repositories} filters={filters} onFiltersChange={vi.fn()} />);

  expect(screen.getByText("建议主题")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "桌面应用" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "UI / 组件" })).toBeInTheDocument();
});

test("maps chinese topic hints to english topic candidates", async () => {
  await i18n.changeLanguage("zh-CN");
  const user = userEvent.setup();
  render(<RepositoryBrowser repositories={repositories} filters={filters} onFiltersChange={vi.fn()} />);

  await user.type(screen.getByRole("searchbox", { name: "搜索主题" }), "桌面");

  expect(screen.getByRole("button", { name: "desktop · 2" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "tauri · 1" })).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the filter tests and verify failure**

Run:

```powershell
cd frontend
npm test -- --run src/components/RepositoryBrowser.test.tsx
```

Expected: FAIL because the current implementation only shows suggested raw topics and does not map Chinese prompts to English topic candidates.

- [ ] **Step 3: Add a small intent-bundle model in `RepositoryBrowser.tsx`**

Add helpers like these:

```tsx
type TopicIntent = {
  id: string;
  labelKey: string;
  aliases: string[];
  topics: string[];
};

const TOPIC_INTENTS: TopicIntent[] = [
  {
    id: "desktop-apps",
    labelKey: "browse.filters.intent.desktopApps",
    aliases: ["desktop", "桌面", "gui"],
    topics: ["desktop", "tauri", "electron", "gui", "cross-platform"],
  },
  {
    id: "ui-components",
    labelKey: "browse.filters.intent.uiComponents",
    aliases: ["ui", "组件", "component"],
    topics: ["ui", "component-library", "design-system", "primitives"],
  },
];

function collectIntentRecommendations(repositories: RepositoryListItem[]): TopicIntent[] {
  const availableTopics = new Set(repositories.flatMap((repository) => repository.topics));
  return TOPIC_INTENTS.filter((intent) =>
    intent.topics.some((topic) => availableTopics.has(topic)),
  );
}
```

Keep selected intent chips separate from raw topic chips:

```tsx
const [selectedIntentIds, setSelectedIntentIds] = useState<string[]>([]);

function resolveEffectiveTopics(selectedTopics: string[], selectedIntentIds: string[]) {
  const intentTopics = selectedIntentIds.flatMap((id) => {
    const intent = TOPIC_INTENTS.find((item) => item.id === id);
    return intent ? intent.topics : [];
  });

  return Array.from(new Set([...selectedTopics, ...intentTopics]));
}
```

- [ ] **Step 4: Update `RepositoryFilters.tsx` to render intent chips and assisted topic results**

Add a candidate formatter like this:

```tsx
function buildTopicCandidates(
  allTopics: string[],
  query: string,
  locale: string,
  repositories: RepositoryListItem[],
): Array<{ topic: string; count: number }> {
  const normalized = query.trim().toLowerCase();
  const topicCounts = new Map<string, number>();

  for (const repository of repositories) {
    for (const topic of repository.topics) {
      topicCounts.set(topic, (topicCounts.get(topic) ?? 0) + 1);
    }
  }

  const assistedTerms =
    locale === "zh-CN" && normalized.includes("桌面")
      ? ["desktop", "tauri", "gui"]
      : locale === "zh-CN" && normalized.includes("组件")
        ? ["ui", "component-library", "design-system"]
        : [];

  return Array.from(new Set([...assistedTerms, ...allTopics]))
    .filter((topic) => topic.includes(normalized) || assistedTerms.includes(topic))
    .map((topic) => ({ topic, count: topicCounts.get(topic) ?? 0 }))
    .filter((item) => item.count > 0)
    .sort((left, right) => right.count - left.count || left.topic.localeCompare(right.topic));
}
```

Render button labels with counts:

```tsx
<button type="button" onClick={() => onToggleTopic(candidate.topic)}>
  {`${candidate.topic} · ${candidate.count}`}
</button>
```

- [ ] **Step 5: Add i18n strings and re-run the filter tests**

Add keys like these in `frontend/src/i18n/resources.ts`:

```ts
enBrowseFilterOverrides["intent.desktopApps"] = "Desktop Apps";
enBrowseFilterOverrides["intent.uiComponents"] = "UI / Components";
zhBrowseFilterOverrides["intent.desktopApps"] = "桌面应用";
zhBrowseFilterOverrides["intent.uiComponents"] = "UI / 组件";
enBrowseFilterOverrides["topicCountLabel"] = "{{topic}} · {{count}}";
zhBrowseFilterOverrides["topicCountLabel"] = "{{topic}} · {{count}}";
```

Run:

```powershell
cd frontend
npm test -- --run src/components/RepositoryBrowser.test.tsx
```

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```powershell
git add frontend/src/components/RepositoryBrowser.tsx frontend/src/components/RepositoryFilters.tsx frontend/src/components/RepositoryBrowser.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: add intent-first topic filters"
```

### Task 4: Show Storage Usage in Settings Without Persisting Telemetry

**Files:**
- Create: `src-tauri/src/system/storage_usage.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/storage_usage_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write the failing backend storage tests**

Create `src-tauri/tests/storage_usage_tests.rs`:

```rust
use std::{fs, path::PathBuf};

use startools_lib::system::storage_usage::compute_storage_usage;

#[test]
fn compute_storage_usage_counts_sqlite_file_and_vector_directory() {
    let temp = tempfile::tempdir().unwrap();
    let sqlite_path = temp.path().join("app.db");
    let vector_path = temp.path().join("vectors");
    fs::write(&sqlite_path, vec![0_u8; 128]).unwrap();
    fs::create_dir_all(&vector_path).unwrap();
    fs::write(vector_path.join("a.bin"), vec![0_u8; 64]).unwrap();
    fs::write(vector_path.join("b.bin"), vec![0_u8; 32]).unwrap();

    let usage = compute_storage_usage(&sqlite_path, &vector_path).unwrap();

    assert_eq!(usage.sqlite_bytes, 128);
    assert_eq!(usage.vector_bytes, 96);
    assert_eq!(usage.total_bytes, 224);
}
```

- [ ] **Step 2: Run the backend storage tests and verify failure**

Run:

```powershell
cd src-tauri
$env:CARGO_TARGET_DIR='target-tests'
cargo test --test storage_usage_tests
```

Expected: FAIL because `system::storage_usage` does not exist.

- [ ] **Step 3: Implement runtime storage measurement**

Create `src-tauri/src/system/storage_usage.rs`:

```rust
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageUsagePayload {
    pub sqlite_bytes: u64,
    pub vector_bytes: u64,
    pub total_bytes: u64,
    pub calculated_at: i64,
}

pub fn compute_storage_usage(sqlite_path: &Path, vector_path: &Path) -> AppResult<StorageUsagePayload> {
    let sqlite_bytes = file_size(sqlite_path)?;
    let vector_bytes = directory_size(vector_path)?;
    let calculated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|err| AppError::Storage(format!("storage usage clock error: {err}")))?
        .as_secs() as i64;

    Ok(StorageUsagePayload {
        sqlite_bytes,
        vector_bytes,
        total_bytes: sqlite_bytes + vector_bytes,
        calculated_at,
    })
}

fn file_size(path: &Path) -> AppResult<u64> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.len()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(err) => Err(AppError::Storage(format!("read file metadata {}: {err}", path.display()))),
    }
}

fn directory_size(path: &Path) -> AppResult<u64> {
    if !path.exists() {
        return Ok(0);
    }

    let mut total = 0_u64;
    for entry in fs::read_dir(path)
        .map_err(|err| AppError::Storage(format!("read dir {}: {err}", path.display())))?
    {
        let entry = entry.map_err(|err| AppError::Storage(format!("read dir entry: {err}")))?;
        let entry_path = entry.path();
        if entry_path.is_dir() {
            total += directory_size(&entry_path)?;
        } else {
            total += file_size(&entry_path)?;
        }
    }

    Ok(total)
}
```

Expose it in `src-tauri/src/commands.rs`:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsPayload {
    pub github_configured: bool,
    pub chat_provider: Option<String>,
    pub chat_model: Option<String>,
    pub chat_configured: bool,
    pub chat_base_url: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub embedding_configured: bool,
    pub embedding_base_url: Option<String>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub local_credentials_notice: String,
    pub storage_usage: Option<StorageUsagePayload>,
}
```

- [ ] **Step 4: Add the settings UI and frontend test**

Update `frontend/src/types.ts`:

```ts
export interface StorageUsagePayload {
  sqlite_bytes: number;
  vector_bytes: number;
  total_bytes: number;
  calculated_at: number;
}

export interface SettingsPayload {
  github_configured: boolean;
  chat_provider: string | null;
  chat_model: string | null;
  chat_configured: boolean;
  chat_base_url: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  embedding_configured: boolean;
  embedding_base_url: string | null;
  input_price_per_million: number | null;
  output_price_per_million: number | null;
  local_credentials_notice: string;
  storage_usage?: StorageUsagePayload | null;
}
```

Add a settings test:

```tsx
test("renders sqlite, vector, and total storage usage", async () => {
  await i18n.changeLanguage("en");
  renderSettingsPage({
    settings: {
      ...baseSettings,
      storage_usage: {
        sqlite_bytes: 1024,
        vector_bytes: 2048,
        total_bytes: 3072,
        calculated_at: 1_776_873_000,
      },
    },
  });

  expect(screen.getByText("SQLite database")).toBeInTheDocument();
  expect(screen.getByText("1 KB")).toBeInTheDocument();
  expect(screen.getByText("2 KB")).toBeInTheDocument();
  expect(screen.getByText("3 KB")).toBeInTheDocument();
});
```

Render a new section in `frontend/src/components/SettingsPage.tsx`:

```tsx
{settings.storage_usage ? (
  <div className="space-y-3 border-t pt-4">
    <h3 className="text-sm font-semibold">{t("settings.storageUsage")}</h3>
    <dl className="grid gap-3 md:grid-cols-3">
      <div>
        <dt className="text-sm text-muted-foreground">{t("settings.sqliteDatabase")}</dt>
        <dd>{formatBytes(settings.storage_usage.sqlite_bytes, currentLocale)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">{t("settings.vectorDatabase")}</dt>
        <dd>{formatBytes(settings.storage_usage.vector_bytes, currentLocale)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">{t("settings.totalLocalStorage")}</dt>
        <dd>{formatBytes(settings.storage_usage.total_bytes, currentLocale)}</dd>
      </div>
    </dl>
  </div>
) : null}
```

- [ ] **Step 5: Run backend and frontend storage tests**

Run:

```powershell
cd src-tauri
$env:CARGO_TARGET_DIR='target-tests'
cargo test --test storage_usage_tests --test command_contract_tests

cd ..\frontend
npm test -- --run src/__tests__/settings-page.test.tsx
```

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```powershell
git add src-tauri/src/system/storage_usage.rs src-tauri/src/commands.rs src-tauri/tests/storage_usage_tests.rs src-tauri/tests/command_contract_tests.rs frontend/src/types.ts frontend/src/components/SettingsPage.tsx frontend/src/__tests__/settings-page.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: show local storage usage in settings"
```

### Task 5: Migrate Internal Event Payloads to Unix Timestamps and Centralize Local-Time Formatting

**Files:**
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/sync_runs.rs`
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/sync_runs_tests.rs`
- Modify: `src-tauri/tests/task_center_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`
- Create: `frontend/src/lib/formatters.ts`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/components/SyncCenter.tsx`
- Modify: `frontend/src/components/TaskCenterPage.tsx`
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
- Modify: `frontend/src/__tests__/sync-center.test.tsx`
- Modify: `frontend/src/__tests__/task-center-page.test.tsx`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write failing contract tests for Unix timestamp payloads**

Add tests like these:

```rust
#[tokio::test]
async fn sync_center_payload_uses_unix_timestamps() {
    let db = Db::in_memory().await.unwrap();
    let run_id = db
        .create_sync_run(NewSyncRun {
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();
    db.finish_sync_run_success(run_id, 1, 1, 1, 0, 0, 0).await.unwrap();

    let payload = db.sync_center_snapshot().await.unwrap();
    assert!(payload.latest.unwrap().started_at_ts > 0);
}

#[tokio::test]
async fn task_center_payload_uses_unix_timestamps() {
    let db = Db::in_memory().await.unwrap();
    seed_task_center_running_task(&db).await;

    let payload = db.task_center_snapshot(TaskCenterFilter::All).await.unwrap();
    assert!(payload.items[0].updated_at_ts > 0);
}
```

- [ ] **Step 2: Run the backend contract tests and verify failure**

Run:

```powershell
cd src-tauri
$env:CARGO_TARGET_DIR='target-tests'
cargo test --test sync_runs_tests --test task_center_tests --test command_contract_tests
```

Expected: FAIL because the payloads still expose string timestamps.

- [ ] **Step 3: Add integer timestamp columns and backfill**

In `src-tauri/src/storage/migrations.rs`, add columns like these:

```rust
ensure_column(pool, "sync_runs", "started_at_ts", "INTEGER").await?;
ensure_column(pool, "sync_runs", "finished_at_ts", "INTEGER").await?;
ensure_column(pool, "tasks", "updated_at_ts", "INTEGER").await?;
ensure_column(pool, "accounts", "last_synced_at_ts", "INTEGER").await?;

sqlx::query(
    "UPDATE sync_runs SET started_at_ts = unixepoch(started_at) WHERE started_at_ts IS NULL AND started_at IS NOT NULL",
)
.execute(pool)
.await?;
sqlx::query(
    "UPDATE sync_runs SET finished_at_ts = unixepoch(finished_at) WHERE finished_at_ts IS NULL AND finished_at IS NOT NULL",
)
.execute(pool)
.await?;
sqlx::query(
    "UPDATE tasks SET updated_at_ts = unixepoch(updated_at) WHERE updated_at_ts IS NULL AND updated_at IS NOT NULL",
)
.execute(pool)
.await?;
sqlx::query(
    "UPDATE accounts SET last_synced_at_ts = unixepoch(last_synced_at) WHERE last_synced_at_ts IS NULL AND last_synced_at IS NOT NULL",
)
.execute(pool)
.await?;
```

Return integer payloads in storage rows:

```rust
pub struct SyncRunPayload {
    pub id: i64,
    pub trigger_source: String,
    pub status: String,
    pub stage: String,
    pub pages_fetched: i64,
    pub starred_seen: i64,
    pub repositories_upserted: i64,
    pub repositories_unstarred: i64,
    pub repositories_metadata_updated: i64,
    pub analysis_tasks_enqueued: i64,
    pub starred_added: i64,
    pub error_message: Option<String>,
    pub started_at_ts: i64,
    pub finished_at_ts: Option<i64>,
    pub changes: Vec<SyncRunChangePayload>,
}
```

```rust
pub struct TaskCenterItemPayload {
    pub task_id: i64,
    pub task_kind: String,
    pub task_label: String,
    pub task_detail: String,
    pub repository_id: Option<i64>,
    pub repository_full_name: Option<String>,
    pub status: String,
    pub updated_at_ts: i64,
    pub last_error: Option<String>,
}
```

- [ ] **Step 4: Add shared frontend formatters and use them in sync/task/status views**

Create `frontend/src/lib/formatters.ts`:

```ts
export function formatBytes(bytes: number, locale: string): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }

  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unitIndex = 0;

  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }

  return `${new Intl.NumberFormat(locale === "zh-CN" ? "zh-CN" : "en-US", {
    maximumFractionDigits: value >= 100 ? 0 : 1,
  }).format(value)} ${units[unitIndex]}`;
}

export function formatUnixTimestamp(
  value: number | null | undefined,
  locale: string,
  fallback = "-",
): string {
  if (value === null || value === undefined) {
    return fallback;
  }

  const date = new Date(value * 1000);
  if (Number.isNaN(date.getTime())) {
    return fallback;
  }

  return new Intl.DateTimeFormat(locale === "zh-CN" ? "zh-CN" : "en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}
```

Use it in `SyncCenter.tsx` and `TaskCenterPage.tsx`:

```tsx
const { t, i18n } = useTranslation();
<DetailRow label={t("sync.run.startedAt")} value={formatUnixTimestamp(run.started_at_ts, i18n.language)} />
<Td className="min-w-[180px]">{formatUnixTimestamp(item.updated_at_ts, i18n.language)}</Td>
```

- [ ] **Step 5: Re-run backend and frontend time-format tests**

Run:

```powershell
cd src-tauri
$env:CARGO_TARGET_DIR='target-tests'
cargo test --test sync_runs_tests --test task_center_tests --test command_contract_tests

cd ..\frontend
npm test -- --run src/__tests__/sync-center.test.tsx src/__tests__/task-center-page.test.tsx src/App.test.tsx
```

Expected: PASS, and the UI tests should assert formatted local-time text rather than raw ISO strings.

- [ ] **Step 6: Commit**

Run:

```powershell
git add src-tauri/src/storage/migrations.rs src-tauri/src/storage/sync_runs.rs src-tauri/src/storage/tasks.rs src-tauri/src/storage/repositories.rs src-tauri/src/commands.rs src-tauri/tests/sync_runs_tests.rs src-tauri/tests/task_center_tests.rs src-tauri/tests/command_contract_tests.rs frontend/src/lib/formatters.ts frontend/src/types.ts frontend/src/components/SyncCenter.tsx frontend/src/components/TaskCenterPage.tsx frontend/src/components/WorkspaceToolbarStatus.tsx frontend/src/__tests__/sync-center.test.tsx frontend/src/__tests__/task-center-page.test.tsx frontend/src/App.test.tsx
git commit -m "feat: use unix timestamps for system event payloads"
```

### Task 6: Run Full Verification and Clean Up Compatibility Edges

**Files:**
- Modify: `frontend/src/i18n/resources.ts`
- Modify: any touched source file from Tasks 1-5 if verification exposes drift

- [ ] **Step 1: Run backend verification**

Run:

```powershell
cd src-tauri
$env:CARGO_TARGET_DIR='target-tests'
cargo test --test ai_finder_tests --test ai_parser_tests --test storage_usage_tests --test sync_runs_tests --test task_center_tests --test command_contract_tests
```

Expected: PASS.

- [ ] **Step 2: Run frontend verification**

Run:

```powershell
cd ..\frontend
npm test
npm run build
```

Expected: PASS for both.

- [ ] **Step 3: Fix any i18n or contract drift immediately**

If verification exposes missing strings or outdated payload fields, apply small compatibility fixes like:

```ts
enSettings["storageUsage"] = "Storage Usage";
enSettings["sqliteDatabase"] = "SQLite database";
enSettings["vectorDatabase"] = "Vector database";
enSettings["totalLocalStorage"] = "Total local storage";
zhSettings["storageUsage"] = "\u5b58\u50a8\u5360\u7528";
zhSettings["sqliteDatabase"] = "SQLite \u6570\u636e\u5e93";
zhSettings["vectorDatabase"] = "\u5411\u91cf\u6570\u636e\u5e93";
zhSettings["totalLocalStorage"] = "\u672c\u5730\u603b\u5360\u7528";
```

- [ ] **Step 4: Commit**

Run:

```powershell
git add frontend/src/i18n/resources.ts
git commit -m "chore: finalize multilingual search and storage UX strings"
```

## Self-Review

### Spec Coverage

- Locale-aware primary path: Task 1 and Task 2.
- Direct semantic retrieval plus enhancement-only fallback: Task 1.
- Merged ranking and dedupe: Task 1.
- Intent-first topic filtering: Task 3.
- Chinese-assisted English topic lookup: Task 3.
- Settings storage usage metrics: Task 4.
- Runtime telemetry not persisted in settings: Task 4.
- Unix timestamp payloads and local-time rendering: Task 5.
- Final regression sweep: Task 6.

No approved spec section is intentionally unassigned.

### Placeholder Scan

- No `TODO`, `TBD`, or `implement later` markers remain.
- Every task includes files, explicit commands, and concrete code snippets.
- Compatibility cleanup is limited to verification fallout, not deferred design work.

### Type Consistency

- `AiFinderInput.locale` and `AiFinderPayload.primary_path_locale` are introduced in Task 1 and reused in Task 2.
- `SettingsPayload.storage_usage` is introduced in Task 4 and reused in the settings UI.
- `started_at_ts`, `finished_at_ts`, `updated_at_ts`, and `last_synced_at_ts` are introduced in Task 5 and consumed by the shared formatter in the same task.

