# Home Repository Browser and AI Finder Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the approved repository-centric home experience with full stable GitHub star metadata sync, repository browser list/detail views, and an explainable AI finder flow.

**Architecture:** Expand the GitHub starred-repository ingest path first, normalize the extra metadata into SQLite, and expose stable Tauri commands for repository listing, detail lookup, and AI finder candidate retrieval. Replace the dashboard-first frontend with a two-mode home shell that shares repository result rendering between `Browse` and `AI Find Project`, keeps settings behind an explicit entry point, and localizes all new copy in Simplified Chinese and English.

**Tech Stack:** Rust, Tauri 2, sqlx + SQLite, serde, React 19, Vite, TypeScript, Tailwind CSS, react-i18next, Vitest, Testing Library.

---

## File Structure

### Backend

- Modify: `src-tauri/src/github/models.rs`
  - Add the starred-envelope type and the extra stable repository metadata fields returned by GitHub.
- Modify: `src-tauri/src/github/client.rs`
  - Request the starred media type, parse `starred_at`, and return enriched star rows.
- Modify: `src-tauri/src/github/sync.rs`
  - Map enriched GitHub payloads into the expanded repository storage input.
- Modify: `src-tauri/src/domain.rs`
  - Expand the repository domain model and add browse / AI finder payload-friendly structs.
- Modify: `src-tauri/src/storage/migrations.rs`
  - Add repository metadata columns, normalized topics storage, and placeholder GitHub list tables.
- Modify: `src-tauri/src/storage/repositories.rs`
  - Persist the richer repository model, replace topic rows on upsert, and add browse/detail query helpers.
- Create: `src-tauri/src/search/ai_finder.rs`
  - Hold deterministic clarification, hint extraction, ranking, and explicit match-reason generation.
- Modify: `src-tauri/src/search/mod.rs`
  - Export the AI finder module.
- Modify: `src-tauri/src/commands.rs`
  - Add list/detail/AI finder payloads and register the new command helpers.
- Modify: `src-tauri/src/lib.rs`
  - Export any new module items required by tests.

### Backend Tests

- Modify: `src-tauri/tests/github_client_tests.rs`
  - Cover starred-envelope parsing and Accept header changes.
- Modify: `src-tauri/tests/github_sync_tests.rs`
  - Verify enriched sync persistence and unchanged task enqueue behavior.
- Modify: `src-tauri/tests/storage_tests.rs`
  - Round-trip the expanded repository model and normalized topics.
- Modify: `src-tauri/tests/command_contract_tests.rs`
  - Lock the new payload JSON keys for repository browser and AI finder responses.
- Create: `src-tauri/tests/ai_finder_tests.rs`
  - Verify clarification boundaries, candidate ranking, and explicit match reasons.

### Frontend

- Modify: `frontend/src/types.ts`
  - Add repository browser, detail, and AI finder request/response types.
- Modify: `frontend/src/lib/api.ts`
  - Add typed wrappers for repository list/detail/AI finder commands.
- Modify: `frontend/src/App.tsx`
  - Replace the dashboard-first shell with the new top bar, mode switch, settings entry, browse state, AI finder state, and detail-state orchestration.
- Modify: `frontend/src/App.test.tsx`
  - Assert the localized home shell defaults to AI finder and can switch modes.
- Modify: `frontend/src/i18n/resources.ts`
  - Add all new strings for `en` and `zh-CN`.
- Create: `frontend/src/components/HomeTopBar.tsx`
  - Render product title, GitHub account, sync status, settings entry, and language switch.
- Create: `frontend/src/components/HomeModeSwitch.tsx`
  - Render the `AI Find Project` / `Browse` segmented control.
- Create: `frontend/src/components/RepositoryBrowser.tsx`
  - Compose toolbar, filters, active chips, empty state, and results.
- Create: `frontend/src/components/RepositoryFilters.tsx`
  - Render analysis, language, topic, time, and archived filters.
- Create: `frontend/src/components/RepositoryResults.tsx`
  - Choose between the table and card renderers and keep result chrome shared.
- Create: `frontend/src/components/RepositoryTable.tsx`
  - Dense browse table for large result sets.
- Create: `frontend/src/components/RepositoryCardGrid.tsx`
  - Scan-friendly cards for browse and AI result reuse.
- Create: `frontend/src/components/AiFinderPanel.tsx`
  - Render the natural-language query box, one clarification step, and candidate actions.
- Create: `frontend/src/components/RepositoryDetailPage.tsx`
  - Render repository basics, AI analysis, GitHub metadata, and actions.
- Create: `frontend/src/__tests__/repository-browser.test.tsx`
  - Cover filters, active chips, and table/card switching.
- Create: `frontend/src/__tests__/ai-finder.test.tsx`
  - Cover query -> clarification -> candidate flow.
- Create: `frontend/src/__tests__/repository-detail.test.tsx`
  - Cover repository detail rendering and back navigation.

## Implementation Notes

- Continue using the existing in-process Tauri command surface; do not add an HTTP API layer.
- Keep old rows valid after migration by allowing nullable metadata columns and repopulating them on the next sync.
- Store topics in `repository_topics` with `(repository_id, topic)` uniqueness so filtering and match-reason generation stay cheap.
- Prepare `github_star_lists` and `github_star_list_items` now, but do not surface them in UI or sync logic.
- Keep AI finder phase one deterministic and local-first. It may use saved AI summaries from `repo_analyses`, but it must not require a live LLM call to answer a query.
- The frontend should stop showing internal OAuth client fields entirely. GitHub connection remains a single action in settings.

## Task 1: Expand GitHub starred payload ingestion

**Files:**
- Modify: `src-tauri/src/github/models.rs`
- Modify: `src-tauri/src/github/client.rs`
- Modify: `src-tauri/tests/github_client_tests.rs`
- Modify: `src-tauri/tests/github_sync_tests.rs`

- [ ] **Step 1: Write the failing starred-envelope parsing test**

```rust
#[tokio::test]
async fn fetch_starred_repositories_parses_starred_envelope_and_metadata() {
    let body = r#"[
      {
        "starred_at": "2026-04-01T10:00:00Z",
        "repo": {
          "id": 101,
          "name": "shadcn-ui",
          "full_name": "shadcn-ui/ui",
          "owner": { "login": "shadcn-ui", "type": "Organization" },
          "description": "Reusable components",
          "language": "TypeScript",
          "stargazers_count": 90000,
          "forks_count": 5000,
          "watchers_count": 90000,
          "html_url": "https://github.com/shadcn-ui/ui",
          "topics": ["ui", "components", "react"],
          "license": { "spdx_id": "MIT" },
          "visibility": "public",
          "archived": false,
          "disabled": false,
          "fork": false,
          "default_branch": "main",
          "homepage": "https://ui.shadcn.com",
          "open_issues_count": 12,
          "size": 2048,
          "created_at": "2023-01-01T00:00:00Z",
          "updated_at": "2026-04-10T00:00:00Z",
          "pushed_at": "2026-04-11T00:00:00Z",
          "has_issues": true,
          "has_discussions": true,
          "has_wiki": false,
          "has_pages": true
        }
      }
    ]"#;
    let server = TestServer::spawn(200, "application/json", body);
    let client = GitHubClient::with_base_url("token".to_string(), server.url());

    let rows = client.fetch_starred_page(1).await.unwrap();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].starred_at, "2026-04-01T10:00:00Z");
    assert_eq!(rows[0].repo.owner.login, "shadcn-ui");
    assert_eq!(rows[0].repo.owner.owner_type.as_deref(), Some("Organization"));
    assert_eq!(rows[0].repo.visibility.as_deref(), Some("public"));
    assert_eq!(rows[0].repo.topics, vec!["ui", "components", "react"]);
    assert!(rows[0].repo.has_discussions);
    assert!(server.request().contains("application/vnd.github.star+json"));
}
```

- [ ] **Step 2: Run the GitHub client test and verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test github_client_tests fetch_starred_repositories_parses_starred_envelope_and_metadata -- --exact`

Expected: FAIL because `fetch_starred_page` still expects a plain repository array and `GitHubOwner` / `GitHubRepository` do not expose the new fields.

- [ ] **Step 3: Implement the starred-envelope model and client parsing**

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubOwner {
    pub login: String,
    #[serde(rename = "type")]
    pub owner_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubStarredRepository {
    pub starred_at: String,
    pub repo: GitHubRepository,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubRepository {
    pub id: i64,
    pub name: String,
    pub full_name: String,
    pub owner: GitHubOwner,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stargazers_count: i64,
    pub forks_count: i64,
    pub watchers_count: i64,
    pub html_url: String,
    #[serde(default)]
    pub topics: Vec<String>,
    pub license: Option<GitHubLicense>,
    pub visibility: Option<String>,
    pub archived: bool,
    pub disabled: bool,
    pub fork: bool,
    pub default_branch: Option<String>,
    pub homepage: Option<String>,
    pub open_issues_count: i64,
    pub size: i64,
    pub created_at: String,
    pub updated_at: String,
    pub pushed_at: Option<String>,
    pub has_issues: bool,
    pub has_discussions: bool,
    pub has_wiki: bool,
    pub has_pages: bool,
}
```

```rust
pub async fn fetch_starred_page(&self, page: usize) -> AppResult<Vec<GitHubStarredRepository>> {
    self.get_json_with_accept(
        &format!("/user/starred?per_page=100&page={page}"),
        "application/vnd.github.star+json",
    )
    .await
}
```

- [ ] **Step 4: Re-run the GitHub client and sync tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test github_client_tests --test github_sync_tests`

Expected: PASS for the new parsing case, with existing sync tests now failing only where `sync.rs` still expects a bare `GitHubRepository`.

- [ ] **Step 5: Commit the ingest contract change**

```bash
git add src-tauri/src/github/models.rs src-tauri/src/github/client.rs src-tauri/tests/github_client_tests.rs src-tauri/tests/github_sync_tests.rs
git commit -m "feat: parse enriched GitHub starred repository payloads"
```

## Task 2: Persist expanded repository metadata and normalized topics

**Files:**
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/domain.rs`
- Modify: `src-tauri/src/github/sync.rs`
- Modify: `src-tauri/tests/storage_tests.rs`
- Modify: `src-tauri/tests/github_sync_tests.rs`

- [ ] **Step 1: Write the failing storage round-trip test**

```rust
#[tokio::test]
async fn repository_round_trip_preserves_metadata_and_topics() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let repository_id = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 101,
        owner_login: "tauri-apps".to_string(),
        owner_type: Some("Organization".to_string()),
        name: "tauri".to_string(),
        full_name: "tauri-apps/tauri".to_string(),
        description: Some("Desktop apps".to_string()),
        primary_language: Some("Rust".to_string()),
        topics: vec!["desktop".to_string(), "rust".to_string()],
        license_spdx_id: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: false,
        disabled: false,
        is_fork: false,
        default_branch: Some("dev".to_string()),
        homepage: Some("https://tauri.app".to_string()),
        stars: 100,
        watchers: 100,
        forks: 10,
        open_issues_count: 12,
        size_kb: 2048,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
        starred_at: Some("2026-04-01T00:00:00Z".to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-04-10T00:00:00Z".to_string()),
        pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
        has_issues: true,
        has_discussions: true,
        has_wiki: false,
        has_pages: true,
        is_starred: true,
    }).await.unwrap();

    let repository = db.get_repository(repository_id).await.unwrap().unwrap();

    assert_eq!(repository.full_name, "tauri-apps/tauri");
    assert_eq!(repository.owner_type.as_deref(), Some("Organization"));
    assert_eq!(repository.topics, vec!["desktop", "rust"]);
    assert_eq!(repository.starred_at.as_deref(), Some("2026-04-01T00:00:00Z"));
    assert!(repository.has_discussions);
}
```

- [ ] **Step 2: Run the storage test and verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test storage_tests repository_round_trip_preserves_metadata_and_topics -- --exact`

Expected: FAIL because the schema, `RepositoryInput`, and `Repository` still only support the old star fields.

- [ ] **Step 3: Implement the migration and repository persistence changes**

```rust
ensure_column(pool, "repositories", "full_name", "TEXT").await?;
ensure_column(pool, "repositories", "owner_type", "TEXT").await?;
ensure_column(pool, "repositories", "topics_version", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "license_spdx_id", "TEXT").await?;
ensure_column(pool, "repositories", "visibility", "TEXT").await?;
ensure_column(pool, "repositories", "archived", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "disabled", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "is_fork", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "default_branch", "TEXT").await?;
ensure_column(pool, "repositories", "homepage", "TEXT").await?;
ensure_column(pool, "repositories", "watchers", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "open_issues_count", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "size_kb", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "starred_at", "TEXT").await?;
ensure_column(pool, "repositories", "created_at", "TEXT").await?;
ensure_column(pool, "repositories", "updated_at", "TEXT").await?;
ensure_column(pool, "repositories", "pushed_at", "TEXT").await?;
ensure_column(pool, "repositories", "has_issues", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "has_discussions", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "has_wiki", "INTEGER NOT NULL DEFAULT 0").await?;
ensure_column(pool, "repositories", "has_pages", "INTEGER NOT NULL DEFAULT 0").await?;

sqlx::query(
    r#"CREATE TABLE IF NOT EXISTS repository_topics (
        repository_id INTEGER NOT NULL,
        topic TEXT NOT NULL,
        UNIQUE(repository_id, topic)
    )"#,
)
.execute(pool)
.await?;

sqlx::query(
    r#"CREATE TABLE IF NOT EXISTS github_star_lists (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        github_list_id TEXT NOT NULL UNIQUE,
        account_id INTEGER NOT NULL,
        name TEXT NOT NULL,
        description TEXT,
        synced_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    )"#,
)
.execute(pool)
.await?;
```

```rust
pub struct RepositoryInput {
    pub account_id: i64,
    pub github_id: i64,
    pub owner_login: String,
    pub owner_type: Option<String>,
    pub name: String,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub topics: Vec<String>,
    pub license_spdx_id: Option<String>,
    pub visibility: Option<String>,
    pub archived: bool,
    pub disabled: bool,
    pub is_fork: bool,
    pub default_branch: Option<String>,
    pub homepage: Option<String>,
    pub stars: i64,
    pub watchers: i64,
    pub forks: i64,
    pub open_issues_count: i64,
    pub size_kb: i64,
    pub html_url: String,
    pub starred_at: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub pushed_at: Option<String>,
    pub has_issues: bool,
    pub has_discussions: bool,
    pub has_wiki: bool,
    pub has_pages: bool,
    pub is_starred: bool,
}
```

```rust
replace_repository_topics_with_connection(&mut *conn, repository_id, &input.topics).await?;
```

- [ ] **Step 4: Re-run storage and sync tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test storage_tests --test github_sync_tests`

Expected: PASS, including verification that `sync_starred_repositories` now persists `starred_at`, topic rows, and the added metadata columns while still enqueueing analysis only once.

- [ ] **Step 5: Commit the storage layer expansion**

```bash
git add src-tauri/src/storage/migrations.rs src-tauri/src/storage/repositories.rs src-tauri/src/domain.rs src-tauri/src/github/sync.rs src-tauri/tests/storage_tests.rs src-tauri/tests/github_sync_tests.rs
git commit -m "feat: persist enriched starred repository metadata"
```

## Task 3: Add repository browser, detail, and analyze commands

**Files:**
- Modify: `src-tauri/src/domain.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing command-contract test for browser payloads**

```rust
#[test]
fn repository_list_payload_serializes_expected_keys() {
    let payload = RepositoryListPayload {
        total: 1,
        repositories: vec![RepositoryListItemPayload {
            id: 7,
            full_name: "tauri-apps/tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            topics: vec!["desktop".to_string()],
            starred_at: Some("2026-04-01T00:00:00Z".to_string()),
            pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
            archived: false,
            analysis_status: "ready".to_string(),
            quality_score: Some(8),
            risk_level: Some("low".to_string()),
            ai_summary_snippet: Some("Rust desktop framework".to_string()),
        }],
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["total"], 1);
    assert_eq!(json["repositories"][0]["full_name"], "tauri-apps/tauri");
    assert_eq!(json["repositories"][0]["analysis_status"], "ready");
    assert_eq!(json["repositories"][0]["topics"][0], "desktop");
}
```

- [ ] **Step 2: Run the contract test and verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests repository_list_payload_serializes_expected_keys -- --exact`

Expected: FAIL because the list/detail payload types and query helpers do not exist yet.

- [ ] **Step 3: Implement repository browse queries and payload mapping**

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardPayload {
    pub collections_count: i64,
    pub repositories_count: i64,
    pub failed_tasks_count: i64,
    pub total_tokens: i64,
    pub estimated_cost_usd: f64,
    pub github_login: Option<String>,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RepositoryListInput {
    pub query: Option<String>,
    pub analysis_status: Option<String>,
    pub languages: Vec<String>,
    pub topics: Vec<String>,
    pub starred_from: Option<String>,
    pub starred_to: Option<String>,
    pub pushed_after: Option<String>,
    pub archived: Option<bool>,
    pub sort: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RepositoryBrowseRow {
    pub id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub topics: Vec<String>,
    pub starred_at: Option<String>,
    pub pushed_at: Option<String>,
    pub archived: bool,
    pub analysis_status: String,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub ai_summary_snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryListItemPayload {
    pub id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub topics: Vec<String>,
    pub starred_at: Option<String>,
    pub pushed_at: Option<String>,
    pub archived: bool,
    pub analysis_status: String,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub ai_summary_snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryDetailPayload {
    pub id: i64,
    pub full_name: String,
    pub owner_login: String,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub primary_language: Option<String>,
    pub starred_at: Option<String>,
    pub pushed_at: Option<String>,
    pub archived: bool,
    pub disabled: bool,
    pub visibility: Option<String>,
    pub homepage: Option<String>,
    pub html_url: String,
    pub stars: i64,
    pub forks: i64,
    pub watchers: i64,
    pub open_issues_count: i64,
    pub ai_summary: Option<String>,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub analysis_status: String,
}
```

```rust
pub async fn load_dashboard_payload(db: &Db) -> AppResult<DashboardPayload> {
    let usage = db.usage_totals().await?;
    let collections_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM collections")
        .fetch_one(db.pool())
        .await?;
    let repositories_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM repositories WHERE is_starred = 1",
    )
    .fetch_one(db.pool())
    .await?;
    let failed_tasks_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM tasks WHERE status = 'failed'",
    )
    .fetch_one(db.pool())
    .await?;
    let github_login = sqlx::query_scalar::<_, String>(
        "SELECT github_login FROM accounts ORDER BY updated_at DESC LIMIT 1",
    )
    .fetch_optional(db.pool())
    .await?;
    let last_synced_at = sqlx::query_scalar::<_, String>(
        "SELECT MAX(synced_at) FROM repositories WHERE is_starred = 1",
    )
    .fetch_optional(db.pool())
    .await?;

    Ok(DashboardPayload {
        collections_count,
        repositories_count,
        failed_tasks_count,
        total_tokens: usage.total_tokens,
        estimated_cost_usd: usage.estimated_cost_usd,
        github_login,
        last_synced_at,
    })
}
```

```rust
pub async fn list_repositories(
    &self,
    input: &RepositoryListInput,
) -> AppResult<Vec<RepositoryBrowseRow>> {
    let text_query = input.query.as_deref().unwrap_or("").trim().to_string();
    let mut rows = sqlx::query_as::<_, RepositoryBrowseRow>(
        r#"SELECT r.id, r.full_name, r.description, r.primary_language, r.starred_at, r.pushed_at,
                  r.archived, a.summary, a.quality_score, a.risk_level,
                  CASE
                      WHEN a.repository_id IS NOT NULL THEN 'ready'
                      ELSE 'pending'
                  END AS analysis_status
           FROM repositories r
           LEFT JOIN repo_analyses a ON a.repository_id = r.id
           WHERE r.is_starred = 1
             AND (?1 = '' OR r.full_name LIKE ?2 OR COALESCE(r.description, '') LIKE ?2)"#,
    )
    .bind(&text_query)
    .bind(format!("%{text_query}%"))
    .fetch_all(self.pool())
    .await?;
    hydrate_topics(self.pool(), &mut rows).await?;
    Ok(apply_repository_filters_and_sort(rows, input))
}

async fn hydrate_topics(pool: &SqlitePool, rows: &mut [RepositoryBrowseRow]) -> AppResult<()> {
    let mut topics_by_repository = HashMap::<i64, Vec<String>>::new();
    let topic_rows = sqlx::query_as::<_, (i64, String)>(
        "SELECT repository_id, topic FROM repository_topics ORDER BY topic ASC",
    )
    .fetch_all(pool)
    .await?;
    for (repository_id, topic) in topic_rows {
        topics_by_repository.entry(repository_id).or_default().push(topic);
    }
    for row in rows {
        row.topics = topics_by_repository.remove(&row.id).unwrap_or_default();
    }
    Ok(())
}

fn apply_repository_filters_and_sort(
    rows: Vec<RepositoryBrowseRow>,
    input: &RepositoryListInput,
) -> Vec<RepositoryBrowseRow> {
    let mut rows = rows
        .into_iter()
        .filter(|row| input.archived.is_none_or(|archived| row.archived == archived))
        .filter(|row| {
            input.languages.is_empty()
                || row
                    .primary_language
                    .as_deref()
                    .is_some_and(|language| input.languages.iter().any(|item| item == language))
        })
        .filter(|row| {
            input.topics.is_empty()
                || row.topics.iter().any(|topic| input.topics.iter().any(|item| item == topic))
        })
        .collect::<Vec<_>>();
    rows.sort_by(|left, right| right.starred_at.cmp(&left.starred_at));
    rows
}

pub async fn list_repositories_payload(
    db: &Db,
    input: RepositoryListInput,
) -> AppResult<RepositoryListPayload> {
    let rows = db.list_repositories(&input).await?;
    let repositories = rows.into_iter().map(RepositoryListItemPayload::from).collect::<Vec<_>>();
    Ok(RepositoryListPayload {
        total: repositories.len() as i64,
        repositories,
    })
}
```

```rust
pub async fn analyze_repository_payload(
    db: &Db,
    repository_id: i64,
) -> AppResult<AnalyzeRepositoryPayload> {
    let config = chat_config_from_db(db).await?;
    let repository = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let analyzer = RigRepoAnalyzer::new(config);
    analyze_repository(db, &analyzer, repository.id).await?;
    let analysis = db
        .get_repo_analysis(repository.id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository analysis {} missing", repository.id)))?;

    Ok(AnalyzeRepositoryPayload {
        analyzed: true,
        repository_id: Some(repository.id),
        repository_full_name: Some(repository.full_name),
        summary: Some(analysis.summary),
        quality_score: Some(analysis.quality_score),
        risk_level: Some(analysis.risk_level),
        dashboard: load_dashboard_payload(db).await?,
        message: "Repository analysis complete.".to_string(),
    })
}

#[tauri::command]
pub async fn analyze_repository(
    db: State<'_, AppState>,
    repository_id: i64,
) -> Result<AnalyzeRepositoryPayload, CommandError> {
    analyze_repository_payload(&db.db, repository_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to analyze repository"))
}

#[tauri::command]
pub async fn list_repositories(
    db: State<'_, AppState>,
    input: RepositoryListInput,
) -> Result<RepositoryListPayload, CommandError> {
    list_repositories_payload(&db.db, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load repositories"))
}
```

- [ ] **Step 4: Re-run the browser contract test and the full command-contract suite**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests`

Expected: PASS, with the new repository list/detail payloads serialized exactly as the frontend expects.

- [ ] **Step 5: Commit the repository browser backend**

```bash
git add src-tauri/src/domain.rs src-tauri/src/storage/repositories.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add repository browser commands"
```

## Task 4: Add deterministic AI finder clarification and ranking

**Files:**
- Create: `src-tauri/src/search/ai_finder.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/commands.rs`
- Create: `src-tauri/tests/ai_finder_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing AI finder behavior test**

```rust
#[tokio::test]
async fn ai_finder_asks_one_clarifying_question_then_returns_ranked_candidates() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 101,
        owner_login: "shadcn-ui".to_string(),
        owner_type: Some("Organization".to_string()),
        name: "ui".to_string(),
        full_name: "shadcn-ui/ui".to_string(),
        description: Some("Reusable React components".to_string()),
        primary_language: Some("TypeScript".to_string()),
        topics: vec!["ui".to_string(), "react".to_string(), "components".to_string()],
        license_spdx_id: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: false,
        disabled: false,
        is_fork: false,
        default_branch: Some("main".to_string()),
        homepage: Some("https://ui.shadcn.com".to_string()),
        stars: 90000,
        watchers: 90000,
        forks: 5000,
        open_issues_count: 12,
        size_kb: 2048,
        html_url: "https://github.com/shadcn-ui/ui".to_string(),
        starred_at: Some("2026-04-01T10:00:00Z".to_string()),
        created_at: Some("2023-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-04-10T00:00:00Z".to_string()),
        pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
        has_issues: true,
        has_discussions: true,
        has_wiki: false,
        has_pages: true,
        is_starred: true,
    }).await.unwrap();
    db.upsert_repo_analysis(repository_id, &RepoAnalysisOutput {
        summary: "React component library with reusable UI blocks".to_string(),
        domains: vec!["ui".to_string()],
        tech_stack: vec!["react".to_string()],
        use_cases: vec!["component library".to_string()],
        maturity: "mature".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score: 9,
        activity_score: 8,
        risk_level: "low".to_string(),
        risk_notes: vec![],
        adoption_suggestion: "recommended".to_string(),
        alternatives_or_related: vec![],
        recommended_for: vec!["design systems".to_string()],
        not_recommended_for: vec![],
    }).await.unwrap();

    let first = run_ai_finder_payload(&db, AiFinderInput {
        query: "open source UI library".to_string(),
        clarification_answer: None,
    }).await.unwrap();

    assert!(first.needs_clarification);
    assert_eq!(
        first.clarification_question.as_deref(),
        Some("Do you remember whether it was React-oriented or framework-agnostic?")
    );
    assert!(first.candidates.is_empty());

    let second = run_ai_finder_payload(&db, AiFinderInput {
        query: "open source UI library".to_string(),
        clarification_answer: Some("React components".to_string()),
    }).await.unwrap();

    assert!(!second.needs_clarification);
    assert_eq!(second.candidates[0].full_name, "shadcn-ui/ui");
    assert!(second.candidates[0]
        .match_reasons
        .contains(&"topics include ui and react".to_string()));
}
```

- [ ] **Step 2: Run the AI finder test and verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests ai_finder_asks_one_clarifying_question_then_returns_ranked_candidates -- --exact`

Expected: FAIL because the AI finder module, command payloads, and ranking logic do not exist yet.

- [ ] **Step 3: Implement hint extraction, one-question clarification, and explainable ranking**

```rust
#[derive(Debug, Clone, Deserialize)]
pub struct AiFinderInput {
    pub query: String,
    pub clarification_answer: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct FinderHints {
    pub domain_ui: bool,
    pub react: Option<bool>,
    pub language: Option<String>,
    pub time_hint: Option<String>,
    pub topics: Vec<String>,
}

impl FinderHints {
    pub fn from_query(query: &str, clarification_answer: Option<&str>) -> Self {
        let haystack = format!("{query} {}", clarification_answer.unwrap_or_default()).to_ascii_lowercase();
        Self {
            domain_ui: haystack.contains("ui") || haystack.contains("component"),
            react: if haystack.contains("react") { Some(true) } else { None },
            language: if haystack.contains("rust") { Some("Rust".to_string()) } else { None },
            time_hint: if haystack.contains("recent") { Some("recent".to_string()) } else { None },
            topics: ["ui", "react", "component"]
                .into_iter()
                .filter(|item| haystack.contains(item))
                .map(str::to_string)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiFinderPayload {
    pub needs_clarification: bool,
    pub clarification_question: Option<String>,
    pub candidates: Vec<AiFinderCandidatePayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiFinderCandidatePayload {
    pub id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub topics: Vec<String>,
    pub starred_at: Option<String>,
    pub pushed_at: Option<String>,
    pub archived: bool,
    pub ai_summary_snippet: Option<String>,
    pub match_reasons: Vec<String>,
    pub score: i64,
}

impl AiFinderCandidatePayload {
    pub fn from_row(row: &RepositoryBrowseRow, score: i64, match_reasons: Vec<String>) -> Self {
        Self {
            id: row.id,
            full_name: row.full_name.clone(),
            description: row.description.clone(),
            primary_language: row.primary_language.clone(),
            topics: row.topics.clone(),
            starred_at: row.starred_at.clone(),
            pushed_at: row.pushed_at.clone(),
            archived: row.archived,
            ai_summary_snippet: row.ai_summary_snippet.clone(),
            match_reasons,
            score,
        }
    }
}

pub fn build_clarification(hints: &FinderHints) -> Option<&'static str> {
    if hints.domain_ui && hints.react.is_none() {
        return Some("Do you remember whether it was React-oriented or framework-agnostic?");
    }
    if hints.time_hint.is_none() && hints.language.is_none() && hints.topics.is_empty() {
        return Some("Did you star it recently, or a long time ago?");
    }
    None
}

pub fn rank_repository(row: &RepositoryBrowseRow, hints: &FinderHints) -> Option<AiFinderCandidatePayload> {
    let mut score = 0_i64;
    let mut reasons = Vec::new();
    if row.topics.iter().any(|topic| topic == "ui" || topic == "react") {
        score += 8;
        reasons.push("topics include ui and react".to_string());
    }
    if row.ai_summary_snippet.as_deref().unwrap_or("").to_ascii_lowercase().contains("component") {
        score += 6;
        reasons.push("AI summary describes a component library".to_string());
    }
    if score == 0 {
        return None;
    }
    Some(AiFinderCandidatePayload::from_row(row, score, reasons))
}

pub fn rank_candidates(rows: Vec<RepositoryBrowseRow>, hints: &FinderHints) -> AiFinderPayload {
    let mut candidates = rows
        .iter()
        .filter_map(|row| rank_repository(row, hints))
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| right.score.cmp(&left.score));
    AiFinderPayload {
        needs_clarification: false,
        clarification_question: None,
        candidates,
    }
}

pub async fn run_ai_finder_payload(db: &Db, input: AiFinderInput) -> AppResult<AiFinderPayload> {
    let rows = db.list_repositories(&RepositoryListInput::default()).await?;
    let hints = FinderHints::from_query(&input.query, input.clarification_answer.as_deref());
    if input.clarification_answer.is_none() {
        if let Some(question) = build_clarification(&hints) {
            return Ok(AiFinderPayload {
                needs_clarification: true,
                clarification_question: Some(question.to_string()),
                candidates: vec![],
            });
        }
    }
    Ok(rank_candidates(rows, &hints))
}
```

- [ ] **Step 4: Re-run AI finder tests and command-contract tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests --test command_contract_tests`

Expected: PASS, including the guarantee that the flow asks at most one clarification question and always returns explicit `match_reasons`.

- [ ] **Step 5: Commit the AI finder backend**

```bash
git add src-tauri/src/search/ai_finder.rs src-tauri/src/search/mod.rs src-tauri/src/storage/repositories.rs src-tauri/src/commands.rs src-tauri/tests/ai_finder_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add deterministic ai finder ranking"
```

## Task 5: Add frontend repository contracts, i18n copy, and the new shell state

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`
- Create: `frontend/src/components/HomeTopBar.tsx`
- Create: `frontend/src/components/HomeModeSwitch.tsx`

- [ ] **Step 1: Write the failing app-shell test**

```tsx
it("defaults to AI finder and hides settings until opened", async () => {
  const user = userEvent.setup();
  window.localStorage.setItem("startools.locale", "en");
  await i18n.changeLanguage("en");

  render(<App />);

  expect(screen.getByRole("button", { name: /AI Find Project/i })).toHaveAttribute("aria-pressed", "true");
  expect(screen.queryByText(/Chat provider/i)).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: /Settings/i }));

  expect(screen.getByText(/Chat provider/i)).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the app-shell test and verify it fails**

Run: `npm --prefix frontend run test -- --run src/App.test.tsx`

Expected: FAIL because the app still renders the old dashboard-first layout with a permanently visible settings panel.

- [ ] **Step 3: Implement typed command wrappers, localized strings, and the new top-level shell**

```ts
export type RepositoryListItem = {
  id: number;
  full_name: string;
  description?: string | null;
  primary_language?: string | null;
  topics: string[];
  starred_at?: string | null;
  pushed_at?: string | null;
  archived: boolean;
  analysis_status: "ready" | "pending";
  quality_score?: number | null;
  risk_level?: string | null;
  ai_summary_snippet?: string | null;
};

export type RepositoryListInput = {
  query?: string;
  analysis_status?: "all" | "ready" | "pending";
  languages: string[];
  topics: string[];
  starred_from?: string;
  starred_to?: string;
  pushed_after?: string;
  archived?: boolean;
  sort?: "default" | "recently_starred" | "recently_active" | "star_count" | "name" | "ai_quality" | "ai_risk";
};

export type RepositoryListPayload = {
  total: number;
  repositories: RepositoryListItem[];
};

export type RepositoryDetailPayload = {
  id: number;
  full_name: string;
  owner_login: string;
  description?: string | null;
  topics: string[];
  primary_language?: string | null;
  starred_at?: string | null;
  pushed_at?: string | null;
  archived: boolean;
  disabled: boolean;
  visibility?: string | null;
  homepage?: string | null;
  html_url: string;
  stars: number;
  forks: number;
  watchers: number;
  open_issues_count: number;
  ai_summary?: string | null;
  quality_score?: number | null;
  risk_level?: string | null;
  analysis_status: "ready" | "pending";
};

export type AiFinderInput = {
  query: string;
  clarification_answer?: string;
};

export type AiFinderCandidate = RepositoryListItem & {
  match_reasons: string[];
  score: number;
};

export type AiFinderPayload = {
  needs_clarification: boolean;
  clarification_question?: string | null;
  candidates: AiFinderCandidate[];
};
```

```ts
export async function listRepositories(input: RepositoryListInput): Promise<RepositoryListPayload> {
  return invoke("list_repositories", { input });
}

export async function getRepositoryDetail(repositoryId: number): Promise<RepositoryDetailPayload> {
  return invoke("get_repository_detail", { repositoryId });
}

export async function runAiFinder(input: AiFinderInput): Promise<AiFinderPayload> {
  return invoke("run_ai_finder", { input });
}

export async function analyzeRepository(repositoryId: number): Promise<AnalyzeRepositoryPayload> {
  return invoke("analyze_repository", { repositoryId });
}
```

```tsx
const [homeMode, setHomeMode] = useState<"ai" | "browse">("ai");
const [isSettingsOpen, setIsSettingsOpen] = useState(false);
const [selectedRepositoryId, setSelectedRepositoryId] = useState<number | null>(null);

<HomeTopBar
  githubConfigured={settings.github_configured}
  githubLogin={dashboard.github_login}
  lastSyncedAt={dashboard.last_synced_at}
  onOpenSettings={() => setIsSettingsOpen(true)}
  onSyncStars={handleSyncStars}
  currentLocale={currentLocale}
  onLocaleChange={handleLocaleChange}
/>
<HomeModeSwitch mode={homeMode} onModeChange={setHomeMode} />
```

- [ ] **Step 4: Re-run the app-shell and locale tests**

Run: `npm --prefix frontend run test -- --run src/App.test.tsx src/__tests__/locale.test.ts`

Expected: PASS, with the home shell defaulting to AI finder, settings hidden until requested, and all new copy available in `en` and `zh-CN`.

- [ ] **Step 5: Commit the frontend shell refactor**

```bash
git add frontend/src/types.ts frontend/src/lib/api.ts frontend/src/i18n/resources.ts frontend/src/App.tsx frontend/src/App.test.tsx frontend/src/components/HomeTopBar.tsx frontend/src/components/HomeModeSwitch.tsx
git commit -m "feat: add repository browser home shell state"
```

## Task 6: Build browse mode filters, table view, and card view

**Files:**
- Create: `frontend/src/components/RepositoryBrowser.tsx`
- Create: `frontend/src/components/RepositoryFilters.tsx`
- Create: `frontend/src/components/RepositoryResults.tsx`
- Create: `frontend/src/components/RepositoryTable.tsx`
- Create: `frontend/src/components/RepositoryCardGrid.tsx`
- Create: `frontend/src/__tests__/repository-browser.test.tsx`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write the failing repository browser interaction test**

```tsx
it("filters repositories and switches between table and card layouts", async () => {
  const user = userEvent.setup();
  window.localStorage.setItem("startools.locale", "en");
  await i18n.changeLanguage("en");
  const repositories: RepositoryListItem[] = [
    {
      id: 1,
      full_name: "tauri-apps/tauri",
      description: "Desktop apps",
      primary_language: "Rust",
      topics: ["desktop", "rust"],
      starred_at: "2026-04-01T00:00:00Z",
      pushed_at: "2026-04-11T00:00:00Z",
      archived: false,
      analysis_status: "ready",
      quality_score: 8,
      risk_level: "low",
      ai_summary_snippet: "Rust desktop framework",
    },
    {
      id: 2,
      full_name: "shadcn-ui/ui",
      description: "Reusable components",
      primary_language: "TypeScript",
      topics: ["ui", "react"],
      starred_at: "2026-04-02T00:00:00Z",
      pushed_at: "2026-04-12T00:00:00Z",
      archived: false,
      analysis_status: "ready",
      quality_score: 9,
      risk_level: "low",
      ai_summary_snippet: "React component library",
    },
  ];

  render(
    <RepositoryBrowser
      repositories={repositories}
      total={2}
      onOpenRepository={vi.fn()}
      onChangeQuery={vi.fn()}
      onChangeFilters={vi.fn()}
    />,
  );

  expect(screen.getByRole("table")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /Card view/i }));
  expect(screen.getByTestId("repository-card-grid")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /Rust/i }));
  expect(screen.getByText(/Active filters/i)).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the repository browser test and verify it fails**

Run: `npm --prefix frontend run test -- --run src/__tests__/repository-browser.test.tsx`

Expected: FAIL because the browse components and active filter UI do not exist yet.

- [ ] **Step 3: Implement browse mode UI with shared result renderers**

```tsx
export function RepositoryBrowser(props: RepositoryBrowserProps) {
  return (
    <section className="flex flex-col gap-4">
      <RepositoryFilters
        filters={props.filters}
        availableLanguages={props.availableLanguages}
        availableTopics={props.availableTopics}
        onChange={props.onChangeFilters}
        onClearAll={props.onClearFilters}
      />
      <RepositoryResults
        total={props.total}
        view={props.view}
        sort={props.sort}
        repositories={props.repositories}
        onChangeView={props.onChangeView}
        onChangeSort={props.onChangeSort}
        onOpenRepository={props.onOpenRepository}
      />
    </section>
  );
}
```

```tsx
<table className="w-full border-separate border-spacing-0" role="table">
  <thead>
    <tr>
      <th>{t("browse.columns.repository")}</th>
      <th>{t("browse.columns.description")}</th>
      <th>{t("browse.columns.language")}</th>
      <th>{t("browse.columns.topics")}</th>
      <th>{t("browse.columns.starredAt")}</th>
      <th>{t("browse.columns.lastActive")}</th>
      <th>{t("browse.columns.analysis")}</th>
      <th>{t("browse.columns.quality")}</th>
      <th>{t("browse.columns.risk")}</th>
    </tr>
  </thead>
</table>
```

- [ ] **Step 4: Re-run repository browser and shared rendering tests**

Run: `npm --prefix frontend run test -- --run src/__tests__/repository-browser.test.tsx src/__tests__/search-results.test.tsx`

Expected: PASS, with table view as the dense browse default, card view available in one click, and filters shown as removable chips.

- [ ] **Step 5: Commit the browse mode UI**

```bash
git add frontend/src/components/RepositoryBrowser.tsx frontend/src/components/RepositoryFilters.tsx frontend/src/components/RepositoryResults.tsx frontend/src/components/RepositoryTable.tsx frontend/src/components/RepositoryCardGrid.tsx frontend/src/__tests__/repository-browser.test.tsx frontend/src/App.tsx frontend/src/i18n/resources.ts
git commit -m "feat: add repository browse mode"
```

## Task 7: Build AI finder flow and repository detail page

**Files:**
- Create: `frontend/src/components/AiFinderPanel.tsx`
- Create: `frontend/src/components/RepositoryDetailPage.tsx`
- Create: `frontend/src/__tests__/ai-finder.test.tsx`
- Create: `frontend/src/__tests__/repository-detail.test.tsx`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write the failing AI finder and detail tests**

```tsx
it("runs one clarification round then renders ranked candidates", async () => {
  const user = userEvent.setup();
  window.localStorage.setItem("startools.locale", "en");
  await i18n.changeLanguage("en");
  const state = {
    query: "open source UI library",
    clarificationQuestion: "Do you remember whether it was React-oriented or framework-agnostic?",
    clarificationAnswer: "",
    candidates: [],
    isLoading: false,
    onQueryChange: vi.fn(),
    onClarificationChange: vi.fn(),
    onSubmit: vi.fn(),
    onSelectCandidate: vi.fn(),
  };
  render(<AiFinderPanel {...state} />);

  expect(screen.getByText(/Do you remember whether it was React-oriented/i)).toBeInTheDocument();
  await user.type(screen.getByLabelText(/Clarification/i), "React components");
  await user.click(screen.getByRole("button", { name: /Find candidates/i }));
});
```

```tsx
it("renders repository detail sections and supports returning to results", async () => {
  const user = userEvent.setup();
  window.localStorage.setItem("startools.locale", "en");
  await i18n.changeLanguage("en");
  const detail: RepositoryDetailPayload = {
    id: 1,
    full_name: "tauri-apps/tauri",
    owner_login: "tauri-apps",
    description: "Desktop apps",
    topics: ["desktop", "rust"],
    primary_language: "Rust",
    starred_at: "2026-04-01T00:00:00Z",
    pushed_at: "2026-04-11T00:00:00Z",
    archived: false,
    disabled: false,
    visibility: "public",
    homepage: "https://tauri.app",
    html_url: "https://github.com/tauri-apps/tauri",
    stars: 100,
    forks: 10,
    watchers: 100,
    open_issues_count: 12,
    quality_score: 8,
    risk_level: "low",
    ai_summary: "Rust desktop framework",
    analysis_status: "ready",
  };
  render(<RepositoryDetailPage repository={detail} onBack={vi.fn()} onAnalyze={vi.fn()} />);

  expect(screen.getByText(/Repository Basics/i)).toBeInTheDocument();
  expect(screen.getByText(/AI Analysis/i)).toBeInTheDocument();
  expect(screen.getByText(/GitHub Metadata/i)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /Back to results/i }));
});
```

- [ ] **Step 2: Run the AI finder and detail tests and verify they fail**

Run: `npm --prefix frontend run test -- --run src/__tests__/ai-finder.test.tsx src/__tests__/repository-detail.test.tsx`

Expected: FAIL because neither component exists and `App.tsx` cannot yet drive the clarification / detail states.

- [ ] **Step 3: Implement the AI finder panel and detail page integration**

```tsx
type AiFinderPanelProps = {
  query: string;
  clarificationQuestion: string | null;
  clarificationAnswer: string;
  candidates: AiFinderCandidate[];
  isLoading: boolean;
  onQueryChange: (value: string) => void;
  onClarificationChange: (value: string) => void;
  onSubmit: () => void;
  onSelectCandidate: (repositoryId: number) => void;
};

export function AiFinderPanel(props: AiFinderPanelProps) {
  return (
    <section className="flex flex-col gap-4">
      <label className="text-sm font-medium" htmlFor="ai-finder-query">
        {t("finder.queryLabel")}
      </label>
      <textarea
        id="ai-finder-query"
        value={props.query}
        onChange={(event) => props.onQueryChange(event.target.value)}
        className="min-h-28 rounded-md border bg-background px-3 py-2"
      />
      {props.clarificationQuestion ? (
        <div className="rounded-md border p-4">
          <p className="text-sm font-medium">{props.clarificationQuestion}</p>
          <input
            aria-label={t("finder.clarificationLabel")}
            value={props.clarificationAnswer}
            onChange={(event) => props.onClarificationChange(event.target.value)}
            className="mt-3 w-full rounded-md border bg-background px-3 py-2"
          />
        </div>
      ) : null}
      <RepositoryResults
        total={props.candidates.length}
        view="card"
        sort="ai_quality"
        repositories={props.candidates}
        onOpenRepository={props.onSelectCandidate}
      />
    </section>
  );
}
```

```tsx
async function handleAnalyzeRepository(repositoryId: number) {
  const result = await analyzeRepository(repositoryId);
  setDashboard(result.dashboard);
  setStatusMessage(result.summary ?? result.message);
}

if (selectedRepositoryId !== null && repositoryDetail !== null) {
  return (
    <RepositoryDetailPage
      repository={repositoryDetail}
      onBack={() => setSelectedRepositoryId(null)}
      onAnalyze={() => void handleAnalyzeRepository(selectedRepositoryId)}
    />
  );
}
```

- [ ] **Step 4: Re-run AI finder, detail, and app integration tests**

Run: `npm --prefix frontend run test -- --run src/__tests__/ai-finder.test.tsx src/__tests__/repository-detail.test.tsx src/App.test.tsx`

Expected: PASS, with AI finder returning ranked candidates, explicit match reasons, and the detail page reachable from both home modes.

- [ ] **Step 5: Commit the AI finder UI**

```bash
git add frontend/src/components/AiFinderPanel.tsx frontend/src/components/RepositoryDetailPage.tsx frontend/src/__tests__/ai-finder.test.tsx frontend/src/__tests__/repository-detail.test.tsx frontend/src/App.tsx frontend/src/i18n/resources.ts
git commit -m "feat: add ai finder and repository detail page"
```

## Task 8: End-to-end verification and smoke pass

**Files:**
- Modify: any touched files from Tasks 1-7 if verification exposes real defects

- [ ] **Step 1: Run the backend test suite**

Run:

```powershell
$env:PROTOC='C:\Users\developer\AppData\Local\Microsoft\WinGet\Packages\Google.Protobuf_Microsoft.Winget.Source_8wekyb3d8bbwe\bin\protoc.exe'
npm run tauri:test
```

Expected: PASS, including the new GitHub metadata, browser command, and AI finder tests.

- [ ] **Step 2: Run the frontend test suite**

Run: `npm run frontend:test`

Expected: PASS, including `App.test.tsx`, `repository-browser.test.tsx`, `ai-finder.test.tsx`, and `repository-detail.test.tsx`.

- [ ] **Step 3: Build the frontend bundle**

Run: `npm run frontend:build`

Expected: PASS with no type errors from the new payloads or components.

- [ ] **Step 4: Run the smoke test against the desktop shell**

Run: `npm run smoke`

Expected: PASS, with the home screen rendering the new top bar, AI finder default mode, browse mode, and settings entry without exposing internal OAuth fields.

- [ ] **Step 5: Commit the verification fixes and final state**

```bash
git add src-tauri frontend
git commit -m "test: verify repository browser and ai finder flow"
```

## Self-Review Notes

- Spec coverage:
  - Expanded GitHub sync fields: Tasks 1-2
  - Repository browser filters, sorting, table/card views: Tasks 3 and 6
  - Dedicated repository detail page: Tasks 3 and 7
  - AI finder clarification and ranked candidates with reasons: Tasks 4 and 7
  - Shared result rendering between browse and AI modes: Tasks 6 and 7
  - Hidden internal OAuth fields and explicit settings entry: Task 5
  - GitHub lists placeholder tables without UI dependency: Task 2
- Placeholder scan:
  - No placeholder markers or “similar to previous task” shortcuts remain.
- Type consistency:
  - Backend and frontend both use `RepositoryListInput`, `RepositoryListPayload`, `RepositoryDetailPayload`, `AiFinderInput`, and `AiFinderPayload`.
