import { FolderGit2 } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import type { GitHubAuthorizationState } from "../types";

interface LoginPageProps {
  authorizationState: GitHubAuthorizationState;
  currentLocale: AppLocale;
  isLoadingSession: boolean;
  isSigningIn: boolean;
  statusMessage: string | null;
  onLocaleChange: (locale: AppLocale) => void | Promise<void>;
  onSignInWithGitHub: () => void;
}

const fieldClassName = "rounded-md border bg-background px-3 py-2 text-sm";
const primaryButtonClassName =
  "inline-flex min-h-10 items-center justify-center gap-2 rounded-md border border-foreground bg-foreground px-4 text-sm font-medium text-background transition-colors hover:bg-foreground/90 disabled:cursor-not-allowed disabled:opacity-60";

export function LoginPage({
  authorizationState,
  currentLocale,
  isLoadingSession,
  isSigningIn,
  statusMessage,
  onLocaleChange,
  onSignInWithGitHub,
}: LoginPageProps) {
  const { t } = useTranslation();
  const buttonLabel = isSigningIn
    ? t("login.waitingForBrowser")
    : isLoadingSession
      ? t("login.loadingSession")
      : t("login.continueWithGitHub");

  return (
    <main className="grid min-h-dvh bg-background px-4 py-6 text-foreground">
      <section className="mx-auto grid w-full max-w-md content-center gap-6">
        <div className="grid gap-2">
          <p className="text-sm text-muted-foreground">{t("app.subtitle")}</p>
          <h1 className="text-3xl font-semibold tracking-normal">{t("app.title")}</h1>
        </div>

        <section className="grid gap-4 rounded-md border p-5" aria-labelledby="login-title">
          <div className="grid gap-2">
            <h2 id="login-title" className="text-xl font-semibold">
              {t("login.title")}
            </h2>
            <p className="text-sm text-muted-foreground">
              {authorizationState === "reauthorization_required"
                ? t("login.reauthorization")
                : t("login.description")}
            </p>
          </div>

          <button
            className={primaryButtonClassName}
            disabled={isLoadingSession || isSigningIn}
            onClick={onSignInWithGitHub}
            type="button"
          >
            <FolderGit2 className="h-4 w-4" />
            <span>{buttonLabel}</span>
          </button>

          {statusMessage ? (
            <p
              aria-atomic="true"
              aria-live="polite"
              className="text-sm text-muted-foreground"
              role="status"
            >
              {statusMessage}
            </p>
          ) : null}
        </section>

        <label className="grid max-w-xs gap-1 text-sm">
          <span className="text-muted-foreground">{t("settings.language")}</span>
          <select
            aria-label={t("settings.language")}
            className={fieldClassName}
            onChange={(event) => {
              void onLocaleChange(event.target.value as AppLocale);
            }}
            value={currentLocale}
          >
            <option value="zh-CN">{"\u4e2d\u6587"}</option>
            <option value="en">EN</option>
          </select>
        </label>
      </section>
    </main>
  );
}
