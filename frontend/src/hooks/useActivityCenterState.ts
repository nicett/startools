import { useCallback, useState } from "react";

import { getActivityCenter } from "../lib/api";
import type { ActivityCenterPayload } from "../types";

type UseActivityCenterStateInput = {
  tauriRuntime: boolean;
};

export function useActivityCenterState({ tauriRuntime }: UseActivityCenterStateInput) {
  const [activityPayload, setActivityPayload] = useState<ActivityCenterPayload | null>(null);

  const refreshActivityCenter = useCallback(async () => {
    if (!tauriRuntime) {
      setActivityPayload(null);
      return null;
    }

    const payload = await getActivityCenter();
    setActivityPayload(payload);
    return payload;
  }, [tauriRuntime]);

  return {
    activityPayload,
    refreshActivityCenter,
  };
}
