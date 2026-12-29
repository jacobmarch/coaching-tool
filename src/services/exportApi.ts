import { invoke } from "@tauri-apps/api/core";

/** A file the app wrote into its exports folder. `path` is shown to the coach so they can find it. */
export interface ExportedFile {
  path: string;
  bytes: number;
}

export interface ImportSummary {
  strategyId: string;
  name: string;
  boardImported: boolean;
  abilities: number;
}

export const exportApi = {
  json: (strategyId: string, includePrivateNotes: boolean) =>
    invoke<ExportedFile>("export_strategy_json", { strategyId, includePrivateNotes }),
  pdf: (strategyId: string, includePrivateNotes: boolean) =>
    invoke<ExportedFile>("export_strategy_pdf", { strategyId, includePrivateNotes }),
  png: (stem: string, bytes: number[]) => invoke<ExportedFile>("export_write_png", { stem, bytes }),
  /** Opens a native save dialog and copies the file. Resolves to null when the coach cancels. */
  saveCopy: (path: string) => invoke<ExportedFile | null>("export_save_copy", { path }),
  importJson: (text: string) => invoke<ImportSummary>("strategy_import_json", { text }),
};
