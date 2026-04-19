import { FolderKanban, Sparkles } from "lucide-react";
import { useTranslation } from "react-i18next";

type HomeMode = "ai" | "browse";

interface HomeModeSwitchProps {
  mode: HomeMode;
  onModeChange: (mode: HomeMode) => void;
}

const baseButtonClassName =
  "inline-flex min-h-10 items-center justify-center gap-2 rounded-md px-4 text-sm font-medium transition-colors";

export function HomeModeSwitch({ mode, onModeChange }: HomeModeSwitchProps) {
  const { t } = useTranslation();

  return (
    <div className="inline-flex w-full max-w-sm rounded-md border bg-muted/30 p-1">
      <button
        aria-pressed={mode === "ai"}
        className={`${baseButtonClassName} flex-1 ${
          mode === "ai" ? "bg-background shadow-sm" : "text-muted-foreground"
        }`}
        onClick={() => onModeChange("ai")}
        type="button"
      >
        <Sparkles className="h-4 w-4" />
        <span>{t("home.mode.ai")}</span>
      </button>
      <button
        aria-pressed={mode === "browse"}
        className={`${baseButtonClassName} flex-1 ${
          mode === "browse" ? "bg-background shadow-sm" : "text-muted-foreground"
        }`}
        onClick={() => onModeChange("browse")}
        type="button"
      >
        <FolderKanban className="h-4 w-4" />
        <span>{t("home.mode.browse")}</span>
      </button>
    </div>
  );
}
