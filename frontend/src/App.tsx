import { useState } from "react";

import { CollectionGallery } from "./components/CollectionGallery";
import { ProgressPanel } from "./components/ProgressPanel";
import { SearchBox } from "./components/SearchBox";
import { SearchResults } from "./components/SearchResults";
import { SettingsPage } from "./components/SettingsPage";
import type { CollectionSummary, SearchResultItem, SettingsPayload } from "./types";

const demoCollections: CollectionSummary[] = [];
const demoResults: SearchResultItem[] = [];
const demoSettings: SettingsPayload = {
  github_configured: false,
  chat_model: null,
  embedding_model: null,
  local_credentials_notice:
    "Credentials are stored locally on this machine and are not uploaded to an application backend.",
};

export function App() {
  const [query, setQuery] = useState("");
  const searchHintId = "semantic-search-hint";

  return (
    <main className="min-h-screen bg-background text-foreground">
      <section className="mx-auto grid min-h-screen max-w-7xl gap-6 px-6 py-8 xl:grid-cols-[minmax(0,1.75fr)_minmax(320px,0.9fr)]">
        <div className="flex flex-col gap-6">
          <header className="flex flex-col gap-4 rounded-md border p-6">
            <div>
              <p className="text-sm text-muted-foreground">GitHub Star AI Manager</p>
              <h1 className="text-3xl font-semibold tracking-normal">StarTools</h1>
            </div>
            <SearchBox
              hintId={searchHintId}
              isSubmitDisabled
              query={query}
              onQueryChange={setQuery}
              onSubmit={() => undefined}
            />
          </header>

          <ProgressPanel
            currentStage="Ready for repository analysis"
            totalTokens={0}
            estimatedCostUsd={0}
            failedTasksCount={0}
          />

          <section className="grid gap-4 lg:grid-cols-[minmax(0,1.35fr)_minmax(280px,0.85fr)]">
            <CollectionGallery collections={demoCollections} isAnalyzing={false} />
            <section className="rounded-md border p-4">
              <div className="mb-4">
                <h2 className="text-xl font-semibold">Semantic Search</h2>
                <p className="mt-1 text-sm text-muted-foreground">
                  The query field is available for layout review. Search execution arrives in Task 13.
                </p>
              </div>
              <SearchResults results={demoResults} />
            </section>
          </section>
        </div>

        <aside className="flex flex-col gap-6">
          <SettingsPage settings={demoSettings} />
        </aside>
      </section>
    </main>
  );
}

export default App;
