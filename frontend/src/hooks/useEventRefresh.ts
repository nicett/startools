import { type DependencyList, useEffect } from "react";

type EventListenerRegistration = (onEvent: () => void) => Promise<() => void>;

export function useEventRefresh(
  enabled: boolean,
  listen: EventListenerRegistration,
  refresh: () => Promise<unknown>,
  delayMs: number,
  dependencies: DependencyList,
) {
  useEffect(() => {
    if (!enabled) {
      return;
    }

    let cancelled = false;
    let unlisten: (() => void) | null = null;
    let refreshTimer: number | null = null;

    function scheduleRefresh() {
      if (refreshTimer !== null) {
        window.clearTimeout(refreshTimer);
      }

      refreshTimer = window.setTimeout(() => {
        refreshTimer = null;
        void refresh().catch(() => {
          // Polling remains the fallback when an event-triggered refresh fails.
        });
      }, delayMs);
    }

    void listen(() => {
      if (!cancelled) {
        scheduleRefresh();
      }
    })
      .then((cleanup) => {
        if (cancelled) {
          cleanup();
        } else {
          unlisten = cleanup;
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (refreshTimer !== null) {
        window.clearTimeout(refreshTimer);
      }
      unlisten?.();
    };
  }, dependencies);
}
