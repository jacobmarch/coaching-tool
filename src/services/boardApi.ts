import { invoke } from "@tauri-apps/api/core";

export interface BoardReply {
  revision: number;
  document: unknown | null;
}

export const boardApi = {
  get: (strategyId: string) => invoke<BoardReply>("board_get", { strategyId }),
  save: (strategyId: string, expectedRevision: number, documentJson: string) =>
    invoke<BoardReply>("board_save", { strategyId, expectedRevision, documentJson }),
};
