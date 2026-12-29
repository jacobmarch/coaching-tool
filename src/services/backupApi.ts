import { invoke } from "@tauri-apps/api/core";

export interface BackupInfo {
  schemaVersion: number;
  bytes: number;
}

export interface StagedRestore {
  info: BackupInfo;
  /** False when the backup predates manifests: only the integrity and schema checks ran. */
  checksumVerified: boolean;
}

export interface BackupCreated {
  name: string;
  info: BackupInfo;
}

export interface BackupEntry {
  name: string;
  bytes: number;
  modifiedUnix: number;
}

export const backupApi = {
  create: () => invoke<BackupCreated>("backup_create"),
  list: () => invoke<BackupEntry[]>("backup_list"),
  stageRestore: (name: string) => invoke<StagedRestore>("backup_stage_restore", { name }),
};
