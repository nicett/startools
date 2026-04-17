import { CollectionGallery } from "./components/CollectionGallery";
import type { CollectionSummary } from "./types";

const demoCollections: CollectionSummary[] = [];

export function App() {
  return (
    <main className="min-h-screen bg-background text-foreground">
      <section className="mx-auto flex max-w-6xl flex-col gap-6 px-6 py-8">
        <header>
          <p className="text-sm text-muted-foreground">GitHub Star AI Manager</p>
          <h1 className="text-3xl font-semibold tracking-normal">StarTools</h1>
        </header>
        <CollectionGallery collections={demoCollections} isAnalyzing={true} />
      </section>
    </main>
  );
}

export default App;
