import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { FolderKanban, ListTodo, Settings2, Sparkles } from "lucide-react";

export type AppShellView = "home" | "settings" | "jobs";
export type AppShellHomeMode = "ai" | "browse";

interface AppShellProps {
  activeView: AppShellView;
  homeMode: AppShellHomeMode;
  workspaceTitle: string;
  toolbar: ReactNode;
  children: ReactNode;
  drawers: ReactNode;
  onSwitchHomeMode: (mode: AppShellHomeMode) => void;
  onOpenJobs: () => void;
  onOpenSettings: () => void;
}

export function AppShell({
  activeView,
  homeMode,
  workspaceTitle,
  toolbar,
  children,
  drawers,
  onSwitchHomeMode,
  onOpenJobs,
  onOpenSettings,
}: AppShellProps) {
  const { t } = useTranslation();
  const isSettingsOpen = activeView === "settings";

  return (
    <main className="h-dvh overflow-hidden bg-background text-foreground">
      <section className="grid h-full min-h-0 grid-rows-[auto_minmax(0,1fr)] md:grid-cols-[220px_minmax(0,1fr)] md:grid-rows-1">
        <aside className="flex min-h-0 flex-col border-b bg-muted/20 md:border-b-0 md:border-r">
          <div className="flex items-center justify-between gap-3 border-b px-4 py-3 md:block md:px-5 md:py-5">
            <div className="min-w-0">
              <p className="truncate text-xs text-muted-foreground">{t("app.subtitle")}</p>
              <h1 className="truncate text-xl font-semibold tracking-normal">{t("app.title")}</h1>
            </div>
          </div>

          <nav
            aria-label="Primary"
            className="flex gap-2 overflow-x-auto p-3 md:flex-1 md:flex-col md:overflow-x-visible md:overflow-y-auto md:p-4"
          >
            <ShellNavButton
              active={activeView === "home" && homeMode === "ai"}
              icon={<Sparkles className="h-4 w-4" />}
              label={t("home.mode.ai")}
              onClick={() => onSwitchHomeMode("ai")}
            />
            <ShellNavButton
              active={activeView === "home" && homeMode === "browse"}
              icon={<FolderKanban className="h-4 w-4" />}
              label={t("home.mode.browse")}
              onClick={() => onSwitchHomeMode("browse")}
            />
            <ShellNavButton
              active={activeView === "jobs"}
              icon={<ListTodo className="h-4 w-4" />}
              label={t("jobs.title")}
              onClick={onOpenJobs}
            />
            <ShellNavButton
              active={isSettingsOpen}
              ariaControls="settings-panel"
              ariaExpanded={isSettingsOpen}
              icon={<Settings2 className="h-4 w-4" />}
              label={t("home.topBar.settings")}
              onClick={onOpenSettings}
            />
          </nav>
        </aside>

        <section className="flex min-h-0 min-w-0 flex-col">
          <header aria-label="Workspace toolbar" className="border-b bg-background">
            <div className="grid w-full gap-3 px-4 py-3 lg:px-6">
              <div className="min-w-0">
                <p className="truncate text-lg font-semibold">{workspaceTitle}</p>
              </div>

              <div className="min-w-0">{toolbar}</div>
            </div>
          </header>

          <section
            aria-label="Workspace content"
            className="min-h-0 flex-1 overflow-y-auto px-4 py-4 lg:px-6"
          >
            <div className="grid w-full gap-6">{children}</div>
          </section>
        </section>
      </section>
      {drawers}
    </main>
  );
}

interface ShellNavButtonProps {
  active: boolean;
  icon: ReactNode;
  label: string;
  onClick: () => void;
  ariaControls?: string;
  ariaExpanded?: boolean;
}

function ShellNavButton({
  active,
  icon,
  label,
  onClick,
  ariaControls,
  ariaExpanded,
}: ShellNavButtonProps) {
  return (
    <button
      aria-controls={ariaControls}
      aria-expanded={ariaExpanded}
      aria-pressed={active}
      className={`inline-flex min-h-10 shrink-0 items-center gap-2 rounded-md px-3 text-sm font-medium transition-colors md:w-full ${
        active ? "bg-background shadow-sm" : "text-muted-foreground hover:bg-muted/60"
      }`}
      onClick={onClick}
      type="button"
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}
