# AI Finder Evidence Results Design

Date: 2026-04-20

## Summary

This design tightens the product around the user's main retrieval job:

- describe a repository from memory in natural language,
- receive a short ranked list of plausible matches,
- and confirm the correct project from concrete evidence rather than opaque AI output.

The feature remains a search workflow, not a chat assistant. It keeps a single natural-language entry point, returns candidates immediately, and uses a two-layer result presentation:

- a compact default reason for fast scanning,
- and an expandable evidence view for confirmation.

This design supersedes the clarification behavior described in earlier AI Finder planning. The first result pass should not stop to ask follow-up questions.

## Product Goal

The user problem is not "help me talk to an AI." The actual problem is:

- the user starred a repository long ago,
- they remember characteristics but not the name,
- GitHub's built-in star UI is weak for vague memory recall,
- and AI is only useful if it helps recover the repository quickly and transparently.

The feature therefore needs to optimize for:

1. fast candidate recall from vague descriptions,
2. compact result scanning,
3. trustworthy evidence for confirmation,
4. graceful degradation when semantic retrieval is unavailable.

## Scope

This phase implements:

- a single natural-language AI Finder query flow,
- direct candidate return without clarification prompts,
- ranked hybrid retrieval using lexical signals plus semantic retrieval when configured,
- a two-layer result presentation:
  - compact reason by default,
  - expanded evidence on demand,
- explicit evidence fields for each candidate,
- empty-state and degraded-mode messaging,
- stable result selection behavior in the desktop UI.

## Non-Goals

This phase does not implement:

- multi-turn assistant behavior,
- follow-up clarification questions,
- manual structured filters inside AI Finder,
- automatic vector index prebuild during GitHub sync,
- repository chat or deep per-result conversational analysis.

Browse mode remains the structured narrowing surface. AI Finder stays a focused retrieval tool.

## User Experience

## Entry Model

AI Finder keeps one input only:

- one textarea for natural-language description,
- one submit action,
- no visible language, topic, or time filters in this mode.

Example queries:

- "I starred an open source UI library but forgot the name."
- "There was a Rust RAG project with vector search."
- "A React component library with low-level primitives."

The system should treat these as search intent, not as a request to begin a conversation.

## Query Flow

On submit:

1. validate that the query is non-empty,
2. execute retrieval immediately,
3. show a loading state,
4. return a ranked candidate list,
5. default-select the highest-ranked candidate when results exist.

The system should not pause to ask the user clarifying questions in the first pass. If the query is broad, it should still return the best available `5-10` candidates.

## Result Layout

The preferred desktop layout is a split working surface:

- left side: result list,
- right side: candidate evidence detail.

The list should stay stable while the user changes selection. The page should not reflow heavily between loading, empty, and result states.

## Compact Result Layer

Each candidate in the list should show:

- repository full name,
- short description,
- one primary match reason,
- optional score indicator,
- a minimal metadata line when useful.

The compact view exists for scanning speed. It should avoid dumping every reason into the list.

Example primary reasons:

- `Semantic match: headless React UI library`
- `Topic match: rag, vector-database`
- `Description match: Rust desktop framework`

## Expanded Evidence Layer

The evidence panel for the selected candidate should show:

- repository name and owner,
- description,
- topics,
- primary language,
- starred time,
- recent activity time,
- AI summary or repository summary snippet,
- the full categorized match reasons,
- repository status signals such as archived or analysis status when relevant.

The evidence layer answers one question: "Is this the repository I had in mind?"

## Retrieval Model

## Inputs

Retrieval uses locally stored repository data. The feature should not depend on a live GitHub request during search.

Inputs include:

- repository name,
- full name,
- description,
- topics,
- primary language,
- starred time,
- pushed time,
- archive state,
- saved AI summary,
- repository search profile text used for vector retrieval.

## Retrieval Pipeline

The retrieval pipeline has four stages:

1. lexical recall from local metadata,
2. semantic recall from the repository profile vector store when embedding is configured,
3. hybrid ranking over the merged candidate set,
4. reason generation for compact and expanded result display.

The feature should continue to work when semantic retrieval is unavailable. Semantic search is an enhancement, not a hard dependency.

## Ranking Rules

Ranking should favor:

1. direct metadata matches with strong user intent signals,
2. semantic similarity for vague recollection,
3. supportive evidence such as language, summary, and topic alignment,
4. time signals as tie-break or light adjustment only.

Starred time and recent activity may help sort plausible candidates, but they should not dominate relevance ranking.

## Explanation Model

Every candidate should expose human-readable reasons grouped into stable categories:

- semantic match,
- name or description match,
- topic match,
- summary match,
- activity or maintenance signal.

The compact list shows one primary reason. The evidence panel shows the full grouped explanation.

The system must not fabricate precise evidence from a loose semantic hit. If the match is inferred semantically, it should be labeled as semantic rather than presented as exact metadata agreement.

## Evidence Source Priority

AI helps retrieve candidates, but evidence should prioritize verifiable fields.

When building the explanation, the preferred source order is:

1. GitHub metadata stored locally:
   - name
   - full name
   - description
   - topics
   - primary language
   - starred time
   - pushed time
2. locally stored README-derived or repository-profile text when available,
3. saved AI summary,
4. semantic similarity score and reason.

This keeps the result explainable and avoids an "AI says so" product feel.

## Degraded and Empty States

The UI should distinguish these cases clearly:

### No synced stars

Show that AI Finder needs local GitHub stars before it can search. Do not present this as a failed search.

### Synced stars, embedding not configured

Search still works through lexical retrieval. The UI should indicate that the search is running in a basic retrieval mode rather than full semantic mode.

### Synced stars, semantic mode available, no good matches

Show a no-result state plus short rewrite suggestions, such as:

- describe the use case instead of the name,
- mention the language or framework,
- mention a topic or README keyword you remember.

### Broad query with weak certainty

Return the best candidates anyway. This is preferable to blocking the user with clarification prompts.

## Performance Constraints

This phase accepts on-demand vector document preparation during search, with two limits:

- do not rebuild vector documents that already exist,
- do not trigger unnecessary full-library reindex work for a single query.

First query latency may be higher than later queries. That is acceptable in this phase if the UI remains stable and the search remains correct.

## Testing Strategy

The implementation should cover:

- direct query submission without clarification prompts,
- compact reason rendering,
- evidence panel rendering for the selected result,
- empty and degraded states,
- backend reason categorization and ranking behavior,
- fallback behavior when no embedding configuration exists.

The tests should verify both the user-visible behavior and the command payload shape so the frontend and backend stay aligned.

## Acceptance Criteria

The feature is complete when:

1. the user can describe a forgotten repository in natural language,
2. AI Finder returns a ranked candidate list without asking follow-up questions,
3. each result shows one short primary reason in the list,
4. the selected result shows a full evidence view,
5. the evidence includes description, topics, language, starred time, pushed time, and summary/snippet when available,
6. the feature works without embedding configuration through lexical fallback,
7. semantic retrieval can improve recall when embedding is configured,
8. the UI stays stable when switching between results and states.
