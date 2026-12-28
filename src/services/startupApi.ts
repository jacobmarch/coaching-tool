import { invoke } from "@tauri-apps/api/core";

export interface StartupFailure {
  message: string;
  dataPath: string;
  snapshotPath: string | null;
}

export const startupApi = {
  status: () => invoke<StartupFailure | null>("startup_status"),
};
