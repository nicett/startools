# Task Center And Toolbar Progress Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a first-level task center page plus top-toolbar progress metrics so users can see background sync, analysis, and indexing work as it happens.

**Architecture:** Extend the existing backend dashboard aggregation with repository-scoped progress counts, add a dedicated backend payload for task-center overview and task rows, then wire a new first-level frontend route and a compact toolbar summary that consumes those contracts. Keep the first iteration read-only: visibility, filtering, and navigation only, with no retry actions.

**Tech Stack:** Rust, Tauri 2, sqlx + SQLite, serde/serde_json, React 19, Vite, Vitest, TypeScript, react-i18next, shadcn/ui.

---

## File Structure

### Backend Progress Aggregation

- Modify: `src-tauri/src/storage/tasks.rs`
  - Add query helpers for toolbar repository counts and task-center task rows.
- Modify: `src-tauri/src/commands.rs`
  - Extend `DashboardPayload`.
  - Add `TaskCenterPayload`, `TaskCenterOverviewPayload`, and `TaskCenterItemPayload`.
  - Add the backend helper and Tauri command for task-center data.
- Modify: `src-tauri/src/lib.rs`
  - Register the new Tauri command.
- Create: `src-tauri/tests/task_center_tests.rs`
  - Verify repository-scoped toolbar counts, task-center overview counts, and failed-task filtering.

### Frontend Task Center

- Modify: `frontend/src/types.ts`
  - Add dashboard progress fields and task-center payload types.
- Modify: `frontend/src/lib/api.ts`
  - Add the `getTaskCenter` API call.
- Create: `frontend/src/components/TaskCenterPage.tsx`
  - Render the overview band plus the task list with `All`, `Running`, and `Failed` filters.
- Create: `frontend/src/__tests__/task-center-page.test.tsx`
  - Cover task-center rendering, filters, and empty/error states.
- Modify: `frontend/src/i18n/resources.ts`
  - Add the new task-center and toolbar copy in both locales.

### Frontend Shell And Toolbar

- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
  - Add `Running`, `Pending`, `Failed`, and `Task Center` affordances.
  - Make the `Failed` metric clickable.
- Modify: `frontend/src/App.tsx`
  - Add a first-level `Task Center` navigation state.
  - Load task-center payloads.
  - Route toolbar clicks into the correct task-center filter.
- Modify: `frontend/src/App.test.tsx`
  - Verify the new route, toolbar metrics, and failed-task navigation.

## Implementation Notes

- Toolbar counts remain repository-scoped, not task-scoped.
- Task-center overview and list remain task-scoped.
- `SyncStars` stays visible in task-center rows but does not contribute to repository-scoped toolbar counts because it has no repository id.
- The first iteration is read-only. Do not add retry buttons, side panels, or push updates.
- Keep the existing `currentStage` / `statusMessage` flow for user-triggered actions, then layer the new persistent task metrics on top.

## Task 1: Add backend progress aggregation and task-center payloads

**Files:**
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Create: `src-tauri/tests/task_center_tests.rs`

- [ ] **Step 1: Write the failing backend tests for toolbar counts and failed filtering**

```rust
#[tokio::test]
async fn dashboard_payload_reports_repository_progress_counts() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 42, "tauri-apps/tauri"))
        .await
        .unwrap();

    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: serde_json::json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let claimed = db.claim_next_task().await.unwrap().unwrap();
    assert_eq!(claimed.kind, TaskKind::AnalyzeRepo);

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: serde_json::json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let running_task = db
        .claim_next_task_of_kinds(&[TaskKind::BuildRepoVectorIndex])
        .await
        .unwrap()
        .unwrap();
    db.mark_task_failed(running_task.id, "embedding config missing")
        .await
        .unwrap();

    let dashboard = load_dashboard_payload(&db).await.unwrap();
    assert_eq!(dashboard.running_repositories_count, 1);
    assert_eq!(dashboard.pending_repositories_count, 0);
    assert_eq!(dashboard.failed_repositories_count, 1);
}

#[tokio::test]
async fn task_center_payload_filters_failed_tasks_and_maps_repository_names() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 42, "tauri-apps/tauri"))
        .await
        .unwrap();

    let task_id = db
        .enqueue_task(NewTask {
            kind: TaskKind::BuildRepoVectorIndex,
            payload: serde_json::json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    db.claim_task(task_id).await.unwrap().unwrap();
    db.mark_task_failed(task_id, "embedding config missing")
        .await
        .unwrap();

    let payload = get_task_center_payload(&db, Some("failed".to_string()))
        .await
        .unwrap();

    assert_eq!(payload.overview.failed_count, 1);
    assert_eq!(payload.items.len(), 1);
    assert_eq!(payload.items[0].repository_full_name.as_deref(), Some("tauri-apps/tauri"));
    assert_eq!(payload.items[0].task_label, "Build Index");
    assert_eq!(payload.items[0].status, "failed");
}
```

- [ ] **Step 2: Run the backend tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_center_tests`

Expected: FAIL because `DashboardPayload` does not include progress counts, there is no `get_task_center_payload`, and `tasks.rs` has no task-center query helpers.

- [ ] **Step 3: Implement dashboard progress counts, task-center payloads, and the new Tauri command**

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
    pub running_repositories_count: i64,
    pub pending_repositories_count: i64,
    pub failed_repositories_count: i64,
    pub recent_completed_tasks_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskCenterPayload {
    pub overview: TaskCenterOverviewPayload,
    pub items: Vec<TaskCenterItemPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskCenterOverviewPayload {
    pub running_count: i64,
    pub pending_count: i64,
    pub failed_count: i64,
    pub completed_recent_count: i64,
    pub active_stage_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskCenterItemPayload {
    pub task_id: i64,
    pub task_kind: String,
    pub task_label: String,
    pub repository_id: Option<i64>,
    pub repository_full_name: Option<String>,
    pub status: String,
    pub updated_at: String,
    pub last_error: Option<String>,
}
```

```rust
pub async fn dashboard_repository_task_counts(&self) -> AppResult<(i64, i64, i64, i64)> {
    let row = sqlx::query_as::<_, (i64, i64, i64, i64)>(
        r#"SELECT
            COUNT(DISTINCT CASE
                WHEN status = 'running'
                 AND kind IN ('analyze_repo', 'build_repo_vector_index')
                 AND json_extract(payload_json, '$.repository_id') IS NOT NULL
                THEN json_extract(payload_json, '$.repository_id')
            END) AS running_repositories_count,
            COUNT(DISTINCT CASE
                WHEN status = 'pending'
                 AND kind IN ('analyze_repo', 'build_repo_vector_index')
                 AND json_extract(payload_json, '$.repository_id') IS NOT NULL
                THEN json_extract(payload_json, '$.repository_id')
            END) AS pending_repositories_count,
            COUNT(DISTINCT CASE
                WHEN status = 'failed'
                 AND kind IN ('analyze_repo', 'build_repo_vector_index')
                 AND json_extract(payload_json, '$.repository_id') IS NOT NULL
                THEN json_extract(payload_json, '$.repository_id')
            END) AS failed_repositories_count,
            COUNT(CASE
                WHEN status = 'succeeded'
                 AND completed_at >= datetime('now', '-1 day')
                THEN 1
            END) AS recent_completed_tasks_count
        FROM tasks"#,
    )
    .fetch_one(self.pool())
    .await
    .map_err(|err| AppError::Storage(format!("load dashboard task counts: {err}")))?;

    Ok(row)
}

pub async fn list_task_center_items(
    &self,
    filter: Option<&str>,
) -> AppResult<Vec<TaskCenterItemRow>> {
    let normalized = filter.unwrap_or("all");
    let status_clause = match normalized {
        "running" => "WHERE t.status = 'running'",
        "failed" => "WHERE t.status = 'failed'",
        _ => "",
    };
    let sql = format!(
        r#"SELECT
            t.id,
            t.kind,
            t.status,
            strftime('%Y-%m-%dT%H:%M:%SZ', t.updated_at),
            t.last_error,
            CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER),
            r.full_name
        FROM tasks t
        LEFT JOIN repositories r
          ON r.id = CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
        {status_clause}
        ORDER BY
          CASE t.status
            WHEN 'running' THEN 0
            WHEN 'pending' THEN 1
            WHEN 'failed' THEN 2
            ELSE 3
          END,
          t.updated_at DESC,
          t.id DESC"#
    );

    sqlx::query_as(&sql)
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("list task center items: {err}")))
}
```

```rust
pub async fn get_task_center_payload(
    db: &Db,
    filter: Option<String>,
) -> AppResult<TaskCenterPayload> {
    let overview = db.task_center_overview().await?;
    let items = db.list_task_center_items(filter.as_deref()).await?;

    Ok(TaskCenterPayload {
        overview: TaskCenterOverviewPayload {
            running_count: overview.running_count,
            pending_count: overview.pending_count,
            failed_count: overview.failed_count,
            completed_recent_count: overview.completed_recent_count,
            active_stage_label: overview.active_stage_label,
        },
        items: items
            .into_iter()
            .map(|row| TaskCenterItemPayload {
                task_id: row.task_id,
                task_kind: row.task_kind.clone(),
                task_label: task_label(&row.task_kind),
                repository_id: row.repository_id,
                repository_full_name: row.repository_full_name,
                status: row.status,
                updated_at: row.updated_at,
                last_error: row.last_error,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn get_task_center(
    state: State<'_, AppState>,
    filter: Option<String>,
) -> Result<TaskCenterPayload, CommandError> {
    get_task_center_payload(&state.db, filter)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load task center"))
}
```

- [ ] **Step 4: Re-run the backend tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_center_tests`

Expected: PASS with repository-scoped dashboard counts and task-center failed filtering returning the correct repository and task label.

- [ ] **Step 5: Commit the backend progress contracts**

```bash
git add src-tauri/src/storage/tasks.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/task_center_tests.rs
git commit -m "feat: add task center backend progress payloads"
```

## Task 2: Build the task-center page component and frontend contract types

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/i18n/resources.ts`
- Create: `frontend/src/components/TaskCenterPage.tsx`
- Create: `frontend/src/__tests__/task-center-page.test.tsx`

- [ ] **Step 1: Write the failing frontend test for task-center overview and filters**

```tsx
it("renders overview metrics and switches between all, running, and failed tasks", async () => {
  const user = userEvent.setup();
  const payload: TaskCenterPayload = {
    overview: {
      running_count: 2,
      pending_count: 5,
      failed_count: 1,
      completed_recent_count: 9,
      active_stage_label: "Analyzing repositories and building indexes",
    },
    items: [
      {
        task_id: 1,
        task_kind: "analyze_repo",
        task_label: "Analyze Repository",
        repository_id: 42,
        repository_full_name: "tauri-apps/tauri",
        status: "running",
        updated_at: "2026-04-20T01:00:00Z",
        last_error: null,
      },
      {
        task_id: 2,
        task_kind: "build_repo_vector_index",
        task_label: "Build Index",
        repository_id: 43,
        repository_full_name: "vitejs/vite",
        status: "failed",
        updated_at: "2026-04-20T01:05:00Z",
        last_error: "embedding config missing",
      },
    ],
  };

  render(
    <TaskCenterPage
      activeFilter="all"
      errorMessage={null}
      isLoading={false}
      payload={payload}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("Running")).toBeInTheDocument();
  expect(screen.getByText("2")).toBeInTheDocument();
  expect(screen.getByText("Analyzing repositories and building indexes")).toBeInTheDocument();
  expect(screen.getByText("tauri-apps/tauri")).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Failed" }));

  expect(screen.getByText("embedding config missing")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the task-center page test to verify it fails**

Run: `npm --prefix frontend run test -- --run src/__tests__/task-center-page.test.tsx`

Expected: FAIL because `TaskCenterPayload` and `TaskCenterPage` do not exist yet.

- [ ] **Step 3: Add the frontend types, API call, i18n copy, and task-center page**

```ts
export interface DashboardPayload {
  collections_count: number;
  repositories_count: number;
  failed_tasks_count: number;
  total_tokens: number;
  estimated_cost_usd: number;
  github_login: string | null;
  last_synced_at: string | null;
  running_repositories_count: number;
  pending_repositories_count: number;
  failed_repositories_count: number;
  recent_completed_tasks_count: number;
}

export type TaskCenterFilter = "all" | "running" | "failed";

export interface TaskCenterOverview {
  running_count: number;
  pending_count: number;
  failed_count: number;
  completed_recent_count: number;
  active_stage_label: string;
}

export interface TaskCenterItem {
  task_id: number;
  task_kind: string;
  task_label: string;
  repository_id: number | null;
  repository_full_name: string | null;
  status: "pending" | "running" | "failed" | "succeeded" | "paused";
  updated_at: string;
  last_error: string | null;
}

export interface TaskCenterPayload {
  overview: TaskCenterOverview;
  items: TaskCenterItem[];
}
```

```ts
export function getTaskCenter(filter?: TaskCenterFilter): Promise<TaskCenterPayload> {
  return invoke<TaskCenterPayload>("get_task_center", { filter: filter ?? null });
}
```

```tsx
export function TaskCenterPage({
  activeFilter,
  errorMessage,
  isLoading,
  payload,
  onFilterChange,
}: TaskCenterPageProps) {
  const { t } = useTranslation();

  if (isLoading) {
    return <p>{t("tasks.loading")}</p>;
  }

  if (errorMessage) {
    return <p>{errorMessage}</p>;
  }

  if (!payload) {
    return (
      <section className="grid gap-4">
        <p className="text-sm text-muted-foreground">{t("tasks.empty")}</p>
      </section>
    );
  }

  return (
    <section className="grid gap-4">
      <div className="grid gap-2 sm:grid-cols-4">
        <TaskCenterMetric label={t("tasks.overview.running")} value={payload.overview.running_count} />
        <TaskCenterMetric label={t("tasks.overview.pending")} value={payload.overview.pending_count} />
        <TaskCenterMetric label={t("tasks.overview.failed")} value={payload.overview.failed_count} />
        <TaskCenterMetric label={t("tasks.overview.completed")} value={payload.overview.completed_recent_count} />
      </div>

      <p className="text-sm text-muted-foreground">{payload.overview.active_stage_label}</p>

      <div className="flex gap-2">
        {(["all", "running", "failed"] as const).map((filter) => (
          <button
            key={filter}
            aria-pressed={activeFilter === filter}
            className="rounded-md border px-3 py-1.5 text-sm"
            onClick={() => onFilterChange(filter)}
            type="button"
          >
            {t(`tasks.filters.${filter}`)}
          </button>
        ))}
      </div>

      <div className="grid gap-2">
        {payload.items.map((item) => (
          <article key={item.task_id} className="rounded-md border px-3 py-2">
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <p className="font-medium">{item.task_label}</p>
                <p className="truncate text-sm text-muted-foreground">
                  {item.repository_full_name ?? t("tasks.repository.none")}
                </p>
              </div>
              <span className="text-xs uppercase text-muted-foreground">{item.status}</span>
            </div>
            {item.last_error ? (
              <p className="mt-2 text-sm text-destructive">{item.last_error}</p>
            ) : null}
          </article>
        ))}
      </div>
    </section>
  );
}
```

- [ ] **Step 4: Re-run the task-center page test and verify it passes**

Run: `npm --prefix frontend run test -- --run src/__tests__/task-center-page.test.tsx`

Expected: PASS with overview metrics, filters, and failed-task error text rendering correctly.

- [ ] **Step 5: Commit the task-center component foundation**

```bash
git add frontend/src/types.ts frontend/src/lib/api.ts frontend/src/i18n/resources.ts frontend/src/components/TaskCenterPage.tsx frontend/src/__tests__/task-center-page.test.tsx
git commit -m "feat: add task center page component"
```

## Task 3: Wire the first-level task-center route into the app shell

**Files:**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write the failing shell test for the new first-level route**

```tsx
it("opens task center as a first-level navigation page", async () => {
  const user = userEvent.setup();
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getTaskCenter.mockResolvedValue({
    overview: {
      running_count: 1,
      pending_count: 2,
      failed_count: 0,
      completed_recent_count: 5,
      active_stage_label: "Analyzing repositories and building indexes",
    },
    items: [
      {
        task_id: 1,
        task_kind: "analyze_repo",
        task_label: "Analyze Repository",
        repository_id: 42,
        repository_full_name: "tauri-apps/tauri",
        status: "running",
        updated_at: "2026-04-20T01:00:00Z",
        last_error: null,
      },
    ],
  });

  render(<App />);

  await user.click(screen.getByRole("button", { name: "Task Center" }));

  expect(await screen.findByRole("heading", { name: "Task Center" })).toBeInTheDocument();
  expect(apiMocks.getTaskCenter).toHaveBeenCalledWith(undefined);
  expect(screen.getByText("tauri-apps/tauri")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the app shell test to verify it fails**

Run: `npm --prefix frontend run test -- --run src/App.test.tsx`

Expected: FAIL because the app has no `Task Center` route, no fetch state for task-center payloads, and no nav button.

- [ ] **Step 3: Add the route state, loader, and primary navigation entry**

```tsx
type AppView = "home" | "settings" | "tasks";

const [taskCenterFilter, setTaskCenterFilter] = useState<TaskCenterFilter>("all");
const [taskCenterPayload, setTaskCenterPayload] = useState<TaskCenterPayload | null>(null);
const [isTaskCenterLoading, setIsTaskCenterLoading] = useState(false);
const [taskCenterErrorMessage, setTaskCenterErrorMessage] = useState<string | null>(null);

useEffect(() => {
  if (!tauriRuntime || activeView !== "tasks") {
    return;
  }

  let cancelled = false;
  setIsTaskCenterLoading(true);
  setTaskCenterErrorMessage(null);

  void (async () => {
    try {
      const payload = await getTaskCenter(taskCenterFilter === "all" ? undefined : taskCenterFilter);
      if (!cancelled) {
        setTaskCenterPayload(payload);
      }
    } catch (error) {
      if (!cancelled) {
        setTaskCenterErrorMessage(getErrorMessage(error));
      }
    } finally {
      if (!cancelled) {
        setIsTaskCenterLoading(false);
      }
    }
  })();

  return () => {
    cancelled = true;
  };
}, [activeView, taskCenterFilter, tauriRuntime]);
```

```tsx
<ShellNavButton
  active={activeView === "tasks"}
  icon={<ListTodo className="h-4 w-4" />}
  label={t("tasks.title")}
  onClick={() => {
    setActiveView("tasks");
    setTaskCenterFilter("all");
  }}
/>
```

```tsx
{activeView === "tasks" ? (
  <TaskCenterPage
    activeFilter={taskCenterFilter}
    errorMessage={taskCenterErrorMessage}
    isLoading={isTaskCenterLoading}
    payload={taskCenterPayload}
    onFilterChange={setTaskCenterFilter}
  />
) : isSettingsOpen ? (
  <SettingsPage ... />
) : (
  // existing home content
)}
```

- [ ] **Step 4: Re-run the app shell test and verify it passes**

Run: `npm --prefix frontend run test -- --run src/App.test.tsx`

Expected: PASS with `Task Center` acting as a first-level page and loading task-center data when selected.

- [ ] **Step 5: Commit the shell routing**

```bash
git add frontend/src/App.tsx frontend/src/App.test.tsx
git commit -m "feat: add task center navigation route"
```

## Task 4: Add toolbar progress metrics and failed-task navigation

**Files:**
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write the failing toolbar test for progress metrics and failed navigation**

```tsx
it("shows running and pending metrics in the toolbar and routes failures into task center", async () => {
  const user = userEvent.setup();
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue(connectedSettings);
  apiMocks.getDashboard.mockResolvedValue({
    ...connectedDashboard,
    running_repositories_count: 3,
    pending_repositories_count: 7,
    failed_repositories_count: 2,
    recent_completed_tasks_count: 11,
  });
  apiMocks.getTaskCenter.mockResolvedValue({
    overview: {
      running_count: 3,
      pending_count: 7,
      failed_count: 2,
      completed_recent_count: 11,
      active_stage_label: "Analyzing repositories and building indexes",
    },
    items: [
      {
        task_id: 99,
        task_kind: "build_repo_vector_index",
        task_label: "Build Index",
        repository_id: 42,
        repository_full_name: "tauri-apps/tauri",
        status: "failed",
        updated_at: "2026-04-20T01:05:00Z",
        last_error: "embedding config missing",
      },
    ],
  });

  render(<App />);

  const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
  const status = await within(toolbar).findByRole("region", { name: "Workspace status" });
  expect(within(status).getByText("Running")).toBeInTheDocument();
  expect(within(status).getByText("3")).toBeInTheDocument();
  expect(within(status).getByText("Pending")).toBeInTheDocument();
  expect(within(status).getByText("7")).toBeInTheDocument();

  await user.click(within(status).getByRole("button", { name: "Failed" }));

  expect(await screen.findByRole("heading", { name: "Task Center" })).toBeInTheDocument();
  expect(apiMocks.getTaskCenter).toHaveBeenCalledWith("failed");
});
```

- [ ] **Step 2: Run the toolbar shell test to verify it fails**

Run: `npm --prefix frontend run test -- --run src/App.test.tsx`

Expected: FAIL because the toolbar only shows `Stars`, `Tokens`, `Cost`, and `Failures`, and there is no `Task Center` navigation from the failed metric.

- [ ] **Step 3: Replace the toolbar metrics with progress-aware summary and failed navigation**

```tsx
interface WorkspaceToolbarStatusProps {
  currentLocale: AppLocale;
  currentStage: string | null;
  githubConfigured: boolean;
  githubLogin: string | null;
  isSigningIn: boolean;
  isSyncing: boolean;
  lastSyncedAt: string | null;
  onConnectGitHub: () => void;
  onDisconnectGitHub: () => void;
  onOpenTaskCenter: () => void;
  onOpenFailedTasks: () => void;
  onSyncStars: () => void;
  repositoriesCount: number;
  runningRepositoriesCount: number;
  pendingRepositoriesCount: number;
  failedRepositoriesCount: number;
  statusMessage: string | null;
}
```

```tsx
<dl className="mt-2 grid shrink-0 grid-cols-2 gap-1.5 sm:grid-cols-5">
  <ToolbarMetric label={t("home.workspace.stars")} value={formatCompactNumber(repositoriesCount, currentLocale)} />
  <ToolbarMetric label={t("tasks.overview.running")} value={formatCompactNumber(runningRepositoriesCount, currentLocale)} />
  <ToolbarMetric label={t("tasks.overview.pending")} value={formatCompactNumber(pendingRepositoriesCount, currentLocale)} />
  <ToolbarMetricButton
    label={t("tasks.overview.failed")}
    onClick={onOpenFailedTasks}
    value={formatCompactNumber(failedRepositoriesCount, currentLocale)}
  />
  <ToolbarMetricButton
    label={t("tasks.title")}
    onClick={onOpenTaskCenter}
    value={t("tasks.open")}
  />
</dl>
```

```tsx
<WorkspaceToolbarStatus
  currentLocale={currentLocale}
  currentStage={toolbarCurrentStage}
  failedRepositoriesCount={dashboard.failed_repositories_count}
  githubConfigured={settings.github_configured}
  githubLogin={dashboard.github_login}
  isSigningIn={isSigningIn}
  isSyncing={isSyncing}
  lastSyncedAt={dashboard.last_synced_at}
  onConnectGitHub={handleGitHubLogin}
  onDisconnectGitHub={handleDisconnectGitHub}
  onOpenFailedTasks={() => {
    setActiveView("tasks");
    setTaskCenterFilter("failed");
  }}
  onOpenTaskCenter={() => {
    setActiveView("tasks");
    setTaskCenterFilter("all");
  }}
  onSyncStars={handleSyncStars}
  pendingRepositoriesCount={dashboard.pending_repositories_count}
  repositoriesCount={dashboard.repositories_count}
  runningRepositoriesCount={dashboard.running_repositories_count}
  statusMessage={toolbarStatusMessage}
/>
```

- [ ] **Step 4: Re-run the toolbar shell test and verify it passes**

Run: `npm --prefix frontend run test -- --run src/App.test.tsx`

Expected: PASS with toolbar `Running`, `Pending`, `Failed`, and `Task Center` affordances rendered and failed clicks routing into the failed task-center filter.

- [ ] **Step 5: Commit the toolbar progress summary**

```bash
git add frontend/src/components/WorkspaceToolbarStatus.tsx frontend/src/App.tsx frontend/src/App.test.tsx
git commit -m "feat: add toolbar task progress summary"
```

## Task 5: Add the task-center idle empty state and finish verification

**Files:**
- Modify: `frontend/src/components/TaskCenterPage.tsx`
- Modify: `frontend/src/__tests__/task-center-page.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write the failing task-center test for the idle empty state**

```tsx
it("shows an idle empty state when there are no tasks", () => {
  render(
    <TaskCenterPage
      activeFilter="all"
      errorMessage={null}
      isLoading={false}
      payload={{
        overview: {
          running_count: 0,
          pending_count: 0,
          failed_count: 0,
          completed_recent_count: 0,
          active_stage_label: "No background work is currently active",
        },
        items: [],
      }}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("No background work is currently active")).toBeInTheDocument();
  expect(screen.getByText("No tasks yet")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the task-center page test to verify it fails**

Run: `npm --prefix frontend run test -- --run src/__tests__/task-center-page.test.tsx`
Expected: FAIL because the current component renders an empty list instead of an explicit idle empty state.

- [ ] **Step 3: Implement the idle empty state copy and rendering**

```tsx
if (payload.items.length === 0) {
  return (
    <section className="grid gap-4">
      <div className="grid gap-2 sm:grid-cols-4">
        <TaskCenterMetric label={t("tasks.overview.running")} value={payload.overview.running_count} />
        <TaskCenterMetric label={t("tasks.overview.pending")} value={payload.overview.pending_count} />
        <TaskCenterMetric label={t("tasks.overview.failed")} value={payload.overview.failed_count} />
        <TaskCenterMetric label={t("tasks.overview.completed")} value={payload.overview.completed_recent_count} />
      </div>
      <p className="text-sm text-muted-foreground">{payload.overview.active_stage_label}</p>
      <div className="rounded-md border border-dashed px-4 py-6 text-sm text-muted-foreground">
        <p className="font-medium text-foreground">{t("tasks.emptyTitle")}</p>
        <p className="mt-1">{t("tasks.emptyDescription")}</p>
      </div>
    </section>
  );
}
```

```ts
tasks: {
  title: "Task Center",
  open: "Open",
  loading: "Loading task center...",
  empty: "Task data will appear here once background work starts.",
  emptyTitle: "No tasks yet",
  emptyDescription: "Sync GitHub stars or run repository analysis to populate the queue.",
  overview: {
    running: "Running",
    pending: "Pending",
    failed: "Failed",
    completed: "Recently Completed",
  },
  filters: {
    all: "All",
    running: "Running",
    failed: "Failed",
  },
  repository: {
    none: "No repository",
  },
}
```

- [ ] **Step 4: Re-run the targeted frontend test and verify it passes**

Run: `npm --prefix frontend run test -- --run src/__tests__/task-center-page.test.tsx`
Expected: PASS with the idle task-center empty state rendered.

- [ ] **Step 5: Run the full verification set and commit the finished feature**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_center_tests`
Expected: PASS

Run: `npm --prefix frontend run test -- --run src/__tests__/task-center-page.test.tsx src/App.test.tsx`
Expected: PASS

- [ ] **Step 2: Run the full repository verification set**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS

Run: `npm run frontend:test`
Expected: PASS

Run: `npm run frontend:build`
Expected: PASS

Run: `git diff --check`
Expected: no output

```bash
git add frontend/src/components/TaskCenterPage.tsx frontend/src/__tests__/task-center-page.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: finish task center progress visibility"
```
