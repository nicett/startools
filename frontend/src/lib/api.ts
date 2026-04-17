import { invoke } from "@tauri-apps/api/core";
import type { DashboardPayload, SettingsPayload } from "../types";

export function getDashboard(): Promise<DashboardPayload> {
  return invoke<DashboardPayload>("get_dashboard");
}

export function getSettings(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("get_settings");
}
