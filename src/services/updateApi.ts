// The only module that talks to the updater and relaunch plugins.
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export interface AvailableUpdate {
  version: string;
  notes: string | null;
}

let pending: Update | null = null;

export const updateApi = {
  /** Asks the update server for a newer version. Resolves to null when this build is current. */
  async check(): Promise<AvailableUpdate | null> {
    const update = await check();
    pending = update;
    return update ? { version: update.version, notes: update.body ?? null } : null;
  },
  /** Downloads and runs the installer for the update found by the last check, then restarts the app. */
  async installAndRestart(): Promise<void> {
    if (!pending) throw new Error("No update is waiting to be installed. Check for updates first.");
    await pending.downloadAndInstall();
    await relaunch();
  },
};
