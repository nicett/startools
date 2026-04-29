import { listen } from "@tauri-apps/api/event";
import type { ActivityEventPayload } from "../types";

export const ACTIVITY_EVENT_NAME = "activity:event";

export function listenToActivityEvents(
  onEvent: (payload: ActivityEventPayload) => void,
): Promise<() => void> {
  return listen<ActivityEventPayload>(ACTIVITY_EVENT_NAME, (event) => {
    onEvent(event.payload);
  });
}
