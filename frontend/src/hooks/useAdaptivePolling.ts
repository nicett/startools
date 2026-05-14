import { type DependencyList, useEffect } from "react";

export function useAdaptivePolling(
  enabled: boolean,
  poll: () => Promise<number>,
  errorDelayMs: number,
  dependencies: DependencyList,
) {
  useEffect(() => {
    if (!enabled) {
      return;
    }

    let cancelled = false;
    let timeoutId: number | null = null;

    async function runPoll() {
      try {
        const nextDelayMs = await poll();
        if (!cancelled) {
          timeoutId = window.setTimeout(runPoll, nextDelayMs);
        }
      } catch {
        if (!cancelled) {
          timeoutId = window.setTimeout(runPoll, errorDelayMs);
        }
      }
    }

    void runPoll();

    return () => {
      cancelled = true;
      if (timeoutId !== null) {
        window.clearTimeout(timeoutId);
      }
    };
  }, dependencies);
}
