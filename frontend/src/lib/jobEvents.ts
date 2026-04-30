import { listen } from "@tauri-apps/api/event";

import type { JobEventPayload } from "../types";

export const JOB_EVENT_NAME = "job:event";

export function listenToJobEvents(onEvent: (payload: JobEventPayload) => void) {
  return listen<JobEventPayload>(JOB_EVENT_NAME, (event) => {
    onEvent(event.payload);
  });
}
