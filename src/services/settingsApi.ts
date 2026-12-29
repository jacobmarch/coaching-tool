// The only settings module that talks to Tauri.
import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  version: string;
  dataDir: string;
  exportsDir: string;
  databaseFile: string;
}

export const settingsApi = {
  info: () => invoke<AppInfo>("app_info"),
};
