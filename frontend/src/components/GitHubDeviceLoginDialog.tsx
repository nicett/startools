import { Check, Copy, ExternalLink, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { useDrawerA11y } from "../lib/useDrawerA11y";
import type { GitHubDeviceLoginState } from "../types";

interface GitHubDeviceLoginDialogProps {
  state: GitHubDeviceLoginState;
  onClose: () => void | Promise<void>;
  onOpenBrowser: (url: string) => void | Promise<void>;
}

type CopyStatus = "idle" | "copied" | "failed";

const iconButtonClassName =
  "inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-md border bg-background text-foreground hover:bg-muted";
const commandButtonClassName =
  "inline-flex min-h-10 items-center justify-center gap-2 rounded-md border px-3 text-sm font-medium hover:bg-muted";

export function GitHubDeviceLoginDialog({
  state,
  onClose,
  onOpenBrowser,
}: GitHubDeviceLoginDialogProps) {
  const { t } = useTranslation();
  const dialogRef = useRef<HTMLElement>(null);
  const onCloseRef = useRef(onClose);
  const waitingRef = useRef(state.status === "waiting");
  const lifecycleVersionRef = useRef(0);
  const [copyStatus, setCopyStatus] = useState<CopyStatus>("idle");
  const sessionId = state.status === "idle" ? null : state.session.session_id;

  onCloseRef.current = onClose;
  waitingRef.current = state.status === "waiting";

  const requestClose = useCallback(() => {
    waitingRef.current = false;
    void onCloseRef.current();
  }, []);

  useDrawerA11y(dialogRef, state.status !== "idle", requestClose);

  useEffect(() => {
    const version = ++lifecycleVersionRef.current;
    return () => {
      queueMicrotask(() => {
        if (lifecycleVersionRef.current === version && waitingRef.current) {
          waitingRef.current = false;
          void onCloseRef.current();
        }
      });
    };
  }, []);

  useEffect(() => {
    setCopyStatus("idle");
  }, [sessionId]);

  if (state.status === "idle") {
    return null;
  }

  const { session } = state;
  const statusMessage = getStatusMessage(state, t);
  const expiry = new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(session.expires_at_ts * 1_000));

  async function copyCode() {
    try {
      await navigator.clipboard.writeText(session.user_code);
      setCopyStatus("copied");
    } catch {
      setCopyStatus("failed");
    }
  }

  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-black/45 p-4">
      <section
        ref={dialogRef}
        aria-describedby="github-device-login-description"
        aria-labelledby="github-device-login-title"
        aria-modal="true"
        className="grid w-full max-w-md gap-4 rounded-md border bg-background p-5 text-foreground shadow-2xl"
        role="dialog"
        tabIndex={-1}
      >
        <header className="flex items-start justify-between gap-3">
          <div className="grid gap-1">
            <h2 className="text-lg font-semibold" id="github-device-login-title">
              {t("login.device.title")}
            </h2>
            <p className="text-sm text-muted-foreground" id="github-device-login-description">
              {t("login.device.description")}
            </p>
          </div>
          <button
            aria-label={t("login.device.close")}
            className={iconButtonClassName}
            onClick={requestClose}
            type="button"
          >
            <X aria-hidden="true" className="h-4 w-4" />
          </button>
        </header>

        <div className="grid min-h-24 gap-2 rounded-md border bg-muted/40 p-4">
          <span className="text-xs font-medium text-muted-foreground">
            {t("login.device.codeLabel")}
          </span>
          <code className="select-all font-mono text-2xl font-semibold tracking-normal">
            {session.user_code}
          </code>
          <span className="text-xs text-muted-foreground">
            {t("login.device.expiryLabel", { time: expiry })}
          </span>
        </div>

        <div className="grid min-h-12 content-start gap-1 text-sm" aria-live="polite">
          <p>{statusMessage}</p>
          {state.status === "waiting" && !session.browser_opened ? (
            <p className="text-muted-foreground">{t("login.device.browserOpenFailed")}</p>
          ) : null}
          {copyStatus !== "idle" ? (
            <p className={copyStatus === "failed" ? "text-destructive" : "text-muted-foreground"}>
              {t(`login.device.copyStatus.${copyStatus}`)}
            </p>
          ) : null}
        </div>

        <div className="grid grid-cols-[auto_1fr] gap-2">
          <button
            aria-label={t("login.device.copy")}
            className={iconButtonClassName}
            onClick={() => void copyCode()}
            type="button"
          >
            {copyStatus === "copied" ? (
              <Check aria-hidden="true" className="h-4 w-4" />
            ) : (
              <Copy aria-hidden="true" className="h-4 w-4" />
            )}
          </button>
          <button
            className={commandButtonClassName}
            onClick={() => void onOpenBrowser(session.verification_uri)}
            type="button"
          >
            <ExternalLink aria-hidden="true" className="h-4 w-4" />
            <span>{t("login.device.openGithub")}</span>
          </button>
        </div>

        <button className={commandButtonClassName} onClick={requestClose} type="button">
          {state.status === "waiting" ? t("login.device.cancel") : t("login.device.close")}
        </button>
      </section>
    </div>
  );
}

function getStatusMessage(
  state: Exclude<GitHubDeviceLoginState, { status: "idle" }>,
  t: (key: string, values?: Record<string, string>) => string,
) {
  if (state.status === "failed") {
    return t(`login.device.failure.${state.reason}`);
  }
  if (state.status === "success") {
    return t("login.device.status.success", { login: state.github_login });
  }
  return t(`login.device.status.${state.status}`);
}
