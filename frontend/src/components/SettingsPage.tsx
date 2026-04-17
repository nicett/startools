import type { SettingsPayload } from "../types";

export function SettingsPage({ settings }: { settings: SettingsPayload }) {
  return (
    <section className="rounded-md border p-4">
      <h2 className="text-xl font-semibold">Settings</h2>
      <p className="mt-2 text-sm text-muted-foreground">{settings.local_credentials_notice}</p>
      <dl className="mt-4 grid gap-3 md:grid-cols-3">
        <div>
          <dt className="text-sm text-muted-foreground">GitHub</dt>
          <dd>{settings.github_configured ? "Configured" : "Not configured"}</dd>
        </div>
        <div>
          <dt className="text-sm text-muted-foreground">Chat model</dt>
          <dd>{settings.chat_model ?? "Not configured"}</dd>
        </div>
        <div>
          <dt className="text-sm text-muted-foreground">Embedding model</dt>
          <dd>{settings.embedding_model ?? "Not configured"}</dd>
        </div>
      </dl>
    </section>
  );
}
