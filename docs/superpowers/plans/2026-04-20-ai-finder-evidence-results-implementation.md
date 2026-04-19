# AI Finder Evidence Results Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn AI Finder into a direct natural-language retrieval workflow that returns compact candidate reasons plus an evidence panel without clarification prompts.

**Architecture:** Keep the existing local-first hybrid retrieval path in Rust, but change the AI Finder contract so every search returns candidates immediately, exposes whether the query ran in basic or semantic mode, and provides a primary reason plus grouped evidence for each result. Redesign the React panel into a split desktop surface with a stable result list, a selected-candidate evidence view, and explicit empty/degraded states driven by dashboard/settings context.

**Tech Stack:** Rust, Tauri 2, serde, sqlx + SQLite, React 19, Vite, TypeScript, Vitest, Testing Library, react-i18next.

---

## File Structure

### Backend

- Modify: `src-tauri/src/search/ai_finder.rs`
  - Remove clarification prompting, return immediate candidates, classify reasons into stable groups, and expose the retrieval mode.
- Modify: `src-tauri/src/commands.rs`
  - Keep the command wrapper aligned with the new AI Finder payload shape and search-mode reporting.
- Modify: `src-tauri/tests/ai_finder_tests.rs`
  - Replace clarification-era assertions with direct-result, fallback-mode, and grouped-evidence coverage.
- Modify: `src-tauri/tests/command_contract_tests.rs`
  - Lock the frontend payload keys for the new AI Finder response.

### Frontend

- Modify: `frontend/src/types.ts`
  - Replace clarification-era payload fields with search mode, primary reason, and grouped evidence types.
- Modify: `frontend/src/components/AiFinderPanel.tsx`
  - Rebuild the finder UI into a split results/evidence surface with default selection and stable states.
- Modify: `frontend/src/App.tsx`
  - Pass dashboard/settings-derived context into AI Finder so it can explain no-stars and basic-mode states.
- Modify: `frontend/src/__tests__/ai-finder.test.tsx`
  - Replace the clarification test flow with list/evidence/degraded-state assertions.
- Modify: `frontend/src/i18n/resources.ts`
  - Add the new copy for compact reasons, evidence labels, search-mode messaging, rewrite hints, and empty states.

## Implementation Notes

- Do not add a second query flow. AI Finder remains one textarea plus submit.
- Do not add manual filters in AI Finder. Structured filtering remains in Browse mode only.
- Reuse the existing repository metadata already present on `AiFinderCandidatePayload` for the evidence view.
- Keep the backend payload deterministic and local-only. No live LLM call is allowed during AI Finder query execution.
- Basic retrieval mode means lexical-only search because embedding configuration is incomplete. Semantic mode means vector retrieval was available for the query.
- The result list should stay visually stable while selection changes; the evidence panel should update in place instead of re-laying out the whole page.

## Task 1: Lock the new backend contract with failing tests

**Files:**
- Modify: `src-tauri/tests/ai_finder_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing backend behavior test for immediate results**

```rust
#[tokio::test]
async fn ai_finder_returns_ranked_candidates_without_clarification_round() {
    let db = seeded_db().await;

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "ui library".to_string(),
            clarification_answer: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert!(!payload.candidates.is_empty());
    assert_eq!(payload.candidates[0].full_name, "octo/react-components");
    assert!(!payload.candidates[0].primary_reason.is_empty());
    assert!(!payload.candidates[0].reason_groups.is_empty());
}
```

- [ ] **Step 2: Write the failing command-contract test for frontend keys**

```rust
#[test]
fn ai_finder_payload_serializes_evidence_result_keys() {
    let payload = AiFinderPayload {
        search_mode: "basic".to_string(),
        candidates: vec![AiFinderCandidatePayload {
            id: 7,
            full_name: "tauri-apps/tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            topics: vec!["desktop".to_string()],
            starred_at: Some("2026-04-01T00:00:00Z".to_string()),
            pushed_at: Some("2026-04-11T00:00:00Z".to_string()),
            archived: false,
            analysis_status: "ready".to_string(),
            quality_score: Some(89),
            risk_level: Some("low".to_string()),
            ai_summary_snippet: Some("Rust desktop framework".to_string()),
            primary_reason: "Description match: desktop framework".to_string(),
            reason_groups: vec![AiFinderReasonGroupPayload {
                kind: "metadata".to_string(),
                reasons: vec!["description mentions 'desktop'".to_string()],
            }],
            score: 92,
        }],
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["search_mode"], "basic");
    assert_eq!(json["candidates"][0]["primary_reason"], "Description match: desktop framework");
    assert_eq!(json["candidates"][0]["reason_groups"][0]["kind"], "metadata");
}
```

- [ ] **Step 3: Run the AI Finder backend tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests --test command_contract_tests`

Expected: FAIL because `AiFinderPayload` still exposes clarification fields and `AiFinderCandidatePayload` does not have `primary_reason` or `reason_groups`.

- [ ] **Step 4: Commit the red tests**

```bash
git add src-tauri/tests/ai_finder_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "test: define ai finder evidence result contract"
```

## Task 2: Implement immediate-result AI Finder payloads and grouped evidence

**Files:**
- Modify: `src-tauri/src/search/ai_finder.rs`
- Modify: `src-tauri/src/commands.rs`

- [ ] **Step 1: Implement the new payload types and reason-group model**

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderReasonGroupPayload {
    pub kind: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderPayload {
    pub search_mode: String,
    pub candidates: Vec<AiFinderCandidatePayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderCandidatePayload {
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
    pub primary_reason: String,
    pub reason_groups: Vec<AiFinderReasonGroupPayload>,
    pub score: i64,
}
```

- [ ] **Step 2: Remove clarification branching and classify match reasons**

```rust
pub async fn run_ai_finder_payload_with_vector_store(
    db: &Db,
    input: AiFinderInput,
    vector_store: Option<&dyn VectorStore>,
) -> AppResult<AiFinderPayload> {
    let query = input.query.trim();
    if query.is_empty() {
        return Ok(AiFinderPayload {
            search_mode: "basic".to_string(),
            candidates: vec![],
        });
    }

    let Some(account) = db.current_account().await? else {
        return Ok(AiFinderPayload {
            search_mode: "basic".to_string(),
            candidates: vec![],
        });
    };

    let rows = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await?;
    let semantic_matches = if let Some(store) = vector_store {
        load_semantic_matches(db, &rows, store, query).await?
    } else {
        HashMap::new()
    };
    let search_mode = if vector_store.is_some() { "semantic" } else { "basic" };
    let candidates = rank_candidates(&rows, query, &semantic_matches);

    Ok(AiFinderPayload {
        search_mode: search_mode.to_string(),
        candidates,
    })
}
```

```rust
fn build_reason_groups(reason_facts: &[ReasonFact]) -> Vec<AiFinderReasonGroupPayload> {
    let mut grouped: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for fact in reason_facts {
        grouped
            .entry(fact.kind.as_str())
            .or_default()
            .push(fact.message.clone());
    }

    grouped
        .into_iter()
        .map(|(kind, reasons)| AiFinderReasonGroupPayload {
            kind: kind.to_string(),
            reasons,
        })
        .collect()
}
```

- [ ] **Step 3: Re-run the backend tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests --test command_contract_tests`

Expected: PASS, including lexical fallback and semantic-hit coverage with the new payload shape.

- [ ] **Step 4: Commit the backend contract implementation**

```bash
git add src-tauri/src/search/ai_finder.rs src-tauri/src/commands.rs src-tauri/tests/ai_finder_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: expose ai finder evidence result payloads"
```

## Task 3: Rebuild the AI Finder panel into a split results/evidence surface

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/components/AiFinderPanel.tsx`
- Modify: `frontend/src/__tests__/ai-finder.test.tsx`

- [ ] **Step 1: Write the failing frontend test for compact results and evidence detail**

```tsx
test("renders compact reasons and a selected candidate evidence panel", async () => {
  const user = userEvent.setup();
  const runFinder = vi.fn().mockResolvedValue({
    search_mode: "semantic",
    candidates: [
      {
        id: 42,
        full_name: "tauri-apps/tauri",
        description: "Build smaller desktop apps with web technology.",
        primary_language: "Rust",
        topics: ["desktop", "tauri"],
        starred_at: "2026-04-01T09:00:00Z",
        pushed_at: "2026-04-15T10:00:00Z",
        archived: false,
        analysis_status: "ready",
        quality_score: 91,
        risk_level: "low",
        ai_summary_snippet: "Strong fit for desktop application research.",
        primary_reason: "Semantic match: Rust desktop framework",
        reason_groups: [
          { kind: "semantic", reasons: ["semantic match from saved repository profile (93%)"] },
          { kind: "metadata", reasons: ["description mentions 'desktop'"] },
        ],
        score: 92,
      },
    ],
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

  await user.type(screen.getByRole("textbox", { name: "Describe the project you forgot" }), "rust desktop framework");
  await user.click(screen.getByRole("button", { name: "Find project" }));

  expect(await screen.findByText("Semantic match: Rust desktop framework")).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "tauri-apps/tauri" })).toBeInTheDocument();
  expect(screen.getByText("description mentions 'desktop'")).toBeInTheDocument();
  expect(screen.getByText("Strong fit for desktop application research.")).toBeInTheDocument();
}
```

- [ ] **Step 2: Add the new payload types and split-view component state**

```ts
export interface AiFinderReasonGroup {
  kind: "semantic" | "metadata" | "topic" | "summary" | "activity" | string;
  reasons: string[];
}

export interface AiFinderCandidate extends RepositoryListItem {
  primary_reason: string;
  reason_groups: AiFinderReasonGroup[];
  score: number;
}

export interface AiFinderPayload {
  search_mode: "basic" | "semantic" | string;
  candidates: AiFinderCandidate[];
}
```

```tsx
const [selectedCandidateId, setSelectedCandidateId] = useState<number | null>(null);

useEffect(() => {
  if (candidates.length === 0) {
    setSelectedCandidateId(null);
    return;
  }

  setSelectedCandidateId((current) =>
    current && candidates.some((candidate) => candidate.id === current)
      ? current
      : candidates[0].id,
  );
}, [candidates]);
```

- [ ] **Step 3: Implement degraded and empty states in the panel**

```tsx
if (repositoryCount === 0) {
  return (
    <section className="rounded-md border p-6">
      <h2 className="text-lg font-semibold">{t("finder.empty.noStarsTitle")}</h2>
      <p className="mt-2 text-sm text-muted-foreground">{t("finder.empty.noStarsDescription")}</p>
    </section>
  );
}

{hasSearched && candidates.length === 0 ? (
  <section className="rounded-md border p-6">
    <h2 className="text-lg font-semibold">{t("finder.results.emptyTitle")}</h2>
    <ul className="mt-3 grid gap-2 text-sm text-muted-foreground">
      <li>{t("finder.results.rewriteHintUseCase")}</li>
      <li>{t("finder.results.rewriteHintStack")}</li>
      <li>{t("finder.results.rewriteHintKeyword")}</li>
    </ul>
  </section>
) : null}
```

- [ ] **Step 4: Run the AI Finder frontend test and verify it passes**

Run: `npm --prefix frontend test -- --run src/__tests__/ai-finder.test.tsx`

Expected: PASS with no clarification prompt and a stable evidence panel for the selected result.

- [ ] **Step 5: Commit the panel redesign**

```bash
git add frontend/src/types.ts frontend/src/components/AiFinderPanel.tsx frontend/src/__tests__/ai-finder.test.tsx
git commit -m "feat: redesign ai finder as evidence-first split view"
```

## Task 4: Wire app-level state, localization, and full verification

**Files:**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write the failing app-level test for degraded-mode messaging**

```tsx
test("shows AI Finder basic retrieval messaging when embeddings are not configured", async () => {
  mockGetSettings.mockResolvedValue({
    ...demoSettings,
    github_configured: true,
    embedding_configured: false,
  });
  mockGetDashboard.mockResolvedValue({
    ...emptyDashboard,
    github_login: "octo",
    repositories_count: 24,
  });

  render(<App />);

  expect(await screen.findByText("Basic retrieval mode")).toBeInTheDocument();
});
```

- [ ] **Step 2: Pass app context into AI Finder and add localized copy**

```tsx
<AiFinderPanel
  embeddingConfigured={settings.embedding_configured}
  isRuntimeAvailable={tauriRuntime}
  repositoryCount={dashboard.repositories_count}
  onRunFinder={runAiFinder}
  onSelectCandidate={loadRepositoryDetail}
/>
```

```ts
finder: {
  searchMode: {
    basic: "Basic retrieval mode",
    semantic: "Semantic retrieval mode",
  },
  evidence: {
    title: "Why this matches",
    semantic: "Semantic match",
    metadata: "Name or description match",
    topic: "Topic match",
    summary: "Summary match",
    activity: "Activity signal",
  },
}
```

- [ ] **Step 3: Run the full verification set**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS

Run: `npm run frontend:test`
Expected: PASS

Run: `npm run frontend:build`
Expected: PASS

Run: `git diff --check`
Expected: no output

- [ ] **Step 4: Commit the app wiring and localized strings**

```bash
git add frontend/src/App.tsx frontend/src/i18n/resources.ts frontend/src/App.test.tsx
git commit -m "feat: wire ai finder evidence states into app shell"
```
