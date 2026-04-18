# Home Repository Browser and AI Finder Design

Date: 2026-04-18

## Summary

Refocus the product around the user's actual retrieval workflow:

```text
GitHub star sync -> rich local repository metadata -> repository browser -> AI-assisted "find the repo I forgot"
```

The home screen stops behaving like a lightweight dashboard and becomes the main working surface for exploring starred repositories. It supports two primary modes:

- `AI Find Project`: a controlled natural-language retrieval flow for vague memory lookups.
- `Browse`: a structured repository browser with filters, sorting, table/card views, and a repository detail page.

The first phase expands GitHub sync to capture the full stable set of publicly documented repository metadata, then uses that metadata plus existing AI repository summaries to support better filtering and retrieval.

## Product Goal

The user problem is not "show me more charts about my stars." The real problem is:

- the user starred many repositories over time,
- they often remember only partial clues,
- GitHub's built-in starring UI is not enough to recover a forgotten repository quickly,
- and they want AI search to enhance discovery rather than replace direct browsing.

The product therefore needs:

1. A high-signal repository browser for structured narrowing.
2. An AI-assisted retrieval mode for vague memory recall.
3. A shared data model so AI results and manual browsing reinforce each other.

## Scope

This phase implements:

- A home screen built around repository exploration instead of overview cards.
- Two top-level home modes:
  - `AI Find Project`
  - `Browse`
- Full sync of the stable GitHub repository metadata that is publicly documented and useful for browsing/filtering.
- Repository browser filters for:
  - analysis status
  - language
  - topics
  - star time range
  - recent activity time
  - archived status
- Table and card result views.
- A dedicated repository detail page.
- An AI retrieval flow that:
  - accepts natural-language descriptions,
  - asks at most 1-2 clarification questions,
  - returns candidate repositories,
  - explains why each candidate matches.
- Candidate generation based on GitHub metadata plus existing AI repository summaries.
- Shared result rendering between AI retrieval results and normal browsing results.

## Non-Goals

This phase does not implement:

- Full conversational agent behavior.
- Unlimited multi-turn clarification loops.
- README-based semantic retrieval.
- Full vector-first retrieval as the primary path.
- GitHub Star Lists integration as a guaranteed shipping feature.
- Collection generation as the home screen's main surface.
- Batch background analysis redesign.

Collections remain in the product, but they are no longer the primary home-screen job to be done for this phase.

## External Dependency Boundary

GitHub officially documents:

- starring repositories,
- sorting and filtering within the stars UI,
- and repository metadata available through public APIs.

GitHub also documents `Stars Lists` in the product UI, but the lists feature is explicitly described as public preview and, based on current official docs review, there is no stable public API contract we should rely on for synchronizing those lists in this phase.

This is a design constraint, not a product rejection:

- We will **prepare** the local data model for future GitHub list ingestion.
- We will **not require** GitHub lists to deliver the first usable repository browser and AI finder.

## Home Screen Information Architecture

The home screen becomes the application's primary work surface.

### Top Bar

The top bar keeps only global actions:

- product name,
- current GitHub account,
- sync status,
- settings entry,
- language entry.

It should not compete with the main exploration tasks.

### Primary Mode Switch

The main body starts with two explicit top-level modes:

- `AI Find Project`
- `Browse`

These are not hidden secondary tabs. They represent two distinct retrieval strategies.

### Default Mode

Default home mode is `AI Find Project`.

Reason:

- the user's core job to be done is often "I remember the project, but not the name,"
- this is the strongest product differentiation from GitHub's native star UI,
- and `Browse` remains one click away for structured narrowing.

### Shared Result Model

Both modes use the same underlying repository result renderer and link to the same repository detail page. The product should feel like one exploration system, not two disconnected tools.

## AI Find Project Mode

This mode is a controlled AI retrieval workflow, not an open-ended assistant.

### User Intent

Typical prompts:

- "I starred an open source UI library but forgot its name."
- "I had a Rust desktop framework in my stars."
- "There was a React component library with docs and playgrounds."

### Retrieval Inputs

The first phase uses:

- GitHub repository metadata:
  - name
  - full name
  - description
  - topics
  - primary language
  - star time
  - last activity time
  - archive status
  - other synced metadata when useful
- existing AI repository analysis summary

The first phase does **not** use README summaries as a search source.

### Clarification Strategy

If the user's description is too vague, the system asks at most 1-2 targeted questions.

Examples:

- "Do you remember whether it was React-oriented or framework-agnostic?"
- "Was it more like a component library, a design system, or a UI framework?"
- "Did you star it recently, or a long time ago?"

Clarifications must be chosen for maximum narrowing power. The goal is not conversation for its own sake.

### Candidate Generation

The system converts the description into:

- structured constraints:
  - language
  - time hints
  - archive/activity preferences
  - probable domain
- semantic hints:
  - UI library
  - desktop framework
  - design system
  - data grid
  - icon library

The first phase uses a hybrid ranking approach:

1. Apply structured constraints where the user expressed them.
2. Match descriptive phrases against repository metadata and AI summaries.
3. Rank candidates by combined relevance.

This is intentionally more controlled than a pure chat agent and more useful than a plain filter translator.

### Result Shape

Results are returned as a ranked candidate list, not a single final answer by default.

Each candidate shows:

- repository name,
- description,
- topics,
- language,
- star time,
- recent activity,
- AI analysis status,
- a short AI summary snippet if available,
- explicit match reasons.

Example match reasons:

- `topics include ui and components`
- `AI summary describes a React UI library`
- `recent activity indicates the project is still maintained`

### Follow-Up Actions

From AI results, the user can:

- open the repository detail page,
- switch into `Browse` with filters pre-applied,
- or refine the query once more.

## Browse Mode

Browse mode is the structured exploration surface.

### Layout

The layout has three layers:

1. Toolbar
2. Filter rail
3. Result area

### Toolbar

The toolbar includes:

- text search input,
- mode-specific result count,
- sort selector,
- table/card toggle.

### Filters

The first-phase filters are:

- analysis status
- language
- topics
- star time range
- recent activity time
- archived status

These filters must be composable and visible as active filter chips. Users can clear all filters with one action.

### Views

#### Table View

The table view is the dense default browsing surface for large star collections.

Recommended columns:

- repository name
- description
- language
- topic summary
- starred at
- last active
- AI analysis status
- quality score
- risk level

AI metadata is helpful but secondary in this mode.

#### Card View

The card view is more readable for content scanning and AI-derived interpretation.

Each card shows:

- repository name,
- description,
- topics,
- language,
- star time,
- recent activity,
- analysis status,
- and, when available, a short AI summary.

### Sorting

First-phase sorting supports:

- recently starred
- recently active
- star count
- repository name
- AI quality score
- AI risk level

Default sort:

1. analyzed repositories first,
2. then by most recently starred within each group.

This balances AI usefulness with normal GitHub-like exploration behavior.

## Repository Detail Page

Selecting a repository opens a dedicated detail page.

### Sections

1. **Repository Basics**
   - full name
   - owner
   - external GitHub link
   - description
   - topics
   - language
   - star time
   - recent activity

2. **AI Analysis**
   - summary
   - quality score
   - risk level
   - future room for tags or recommendations

3. **GitHub Metadata**
   - stars
   - forks
   - license
   - visibility
   - archived/disabled/fork status
   - homepage if present

4. **Actions**
   - analyze now / re-analyze
   - open on GitHub
   - return to results

The detail page is where richer AI information can grow over time without overloading the main browser.

## Sync and Data Model Expansion

### First-Phase Sync Principle

Sync the full stable set of publicly documented GitHub fields that are useful for:

- filtering,
- ranking,
- detail display,
- and AI retrieval.

### Recommended Repository Fields

In addition to current fields, the local repository model captures:

- `full_name`
- `owner_login`
- `owner_type`
- `description`
- `topics`
- `language`
- `license`
- `visibility`
- `archived`
- `disabled`
- `fork`
- `default_branch`
- `homepage`
- `stargazers_count`
- `watchers_count`
- `forks_count`
- `open_issues_count`
- `size`
- `starred_at`
- `created_at`
- `updated_at`
- `pushed_at`
- `has_issues`
- `has_discussions`
- `has_wiki`
- `has_pages`

Not every field needs first-phase UI exposure, but syncing them early creates a stable local foundation.

### Topics Storage

Topics should be stored as normalized local data rather than only transient JSON. The browser and AI matcher both need cheap query access to them.

### GitHub Lists Placeholder

Prepare, but do not require, future tables such as:

- `github_star_lists`
- `github_star_list_items`

These remain inactive until a stable ingestion path is confirmed.

## Search and Ranking Strategy

### Phase-One Strategy

The first release of `AI Find Project` should not depend on full semantic vector search to be useful.

Use a layered strategy:

1. structured filters,
2. keyword and phrase matching,
3. AI-summary-aware ranking,
4. clear reasons for candidate selection.

This provides:

- strong explainability,
- deterministic behavior,
- and a natural path to future vector-enhanced ranking.

### Future Enhancement Path

After the browser and hybrid AI retrieval work reliably:

- add README summary as a retrieval source,
- add vector ranking over repository analysis and metadata,
- optionally add collection summaries into later retrieval flows.

## Frontend State Model

The home page should stop using static demo collections/results and instead operate on real local repository payloads.

Recommended frontend state groups:

- sync/account/settings status,
- browse filters and sorting,
- browse result set,
- AI finder session state:
  - user query,
  - clarification question,
  - clarification answer,
  - candidate results,
- current repository detail route state.

The same repository row/card component renders:

- browse results,
- AI candidate results,
- and future saved searches if needed.

## Error Handling

### Sync

If some GitHub metadata fields are absent for a repository, sync should still succeed and store nulls where appropriate.

### AI Finder

If the user query is too vague and no strong clarification is available, the system should:

- ask one focused question,
- or return broad candidates with a note that confidence is low.

It should not loop indefinitely.

### Empty States

If no repositories match:

- explain that no matching starred repositories were found,
- keep the user's query visible,
- offer to switch to `Browse`,
- and allow query refinement immediately.

## Testing Strategy

### Backend

- GitHub sync mapping tests for the newly added repository fields.
- Storage tests for expanded repository persistence.
- Command tests for repository listing/filter/sort payloads.
- AI finder tests for:
  - clarification flow boundaries,
  - candidate ranking shape,
  - explanation payload structure.

### Frontend

- Home mode switching tests.
- Browse filter and sort tests.
- Table/card shared result rendering tests.
- AI finder query -> clarification -> candidate result flow tests.
- Repository detail page rendering tests.

### Verification

- `npm run frontend:test`
- `npm run frontend:build`
- `npm run tauri:test`
- `npm run smoke`

## Acceptance Criteria

- The home screen is centered on repository exploration, not only overview widgets.
- Users can switch between `AI Find Project` and `Browse`.
- Browse mode supports the agreed first-phase filters and sorting.
- Table and card views are both available.
- Repository detail pages exist and show synced GitHub metadata plus AI analysis.
- AI finder can ask at most 1-2 clarifying questions, then return ranked candidates.
- Candidate results include explicit match reasons.
- GitHub sync stores the expanded first-phase metadata fields locally.
- The design does not depend on GitHub Star Lists being available through a stable public API.
