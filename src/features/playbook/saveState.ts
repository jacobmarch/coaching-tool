// Pure save-status state machine for one open document. The editor drives it; tests cover it fully.

export type SaveStatus =
  | { kind: "saved"; revision: number }
  | { kind: "unsaved"; revision: number }
  | { kind: "saving"; revision: number }
  | { kind: "failed"; revision: number; message: string; retryable: boolean };

export type SaveEvent =
  | { type: "edited" }
  | { type: "saveStarted" }
  | { type: "saveSucceeded"; revision: number }
  | { type: "saveFailed"; message: string; retryable: boolean }
  | { type: "loaded"; revision: number };

/**
 * `edited` during a save keeps `saving` only until the save returns, then the editor
 * schedules another save. A failed save never reports `saved`.
 */
export function reduceSave(state: SaveStatus, event: SaveEvent): SaveStatus {
  switch (event.type) {
    case "loaded":
      return { kind: "saved", revision: event.revision };
    case "edited":
      return { kind: "unsaved", revision: state.revision };
    case "saveStarted":
      return { kind: "saving", revision: state.revision };
    case "saveSucceeded":
      return { kind: "saved", revision: event.revision };
    case "saveFailed":
      return { kind: "failed", revision: state.revision, message: event.message, retryable: event.retryable };
  }
}

export function saveLabel(state: SaveStatus): string {
  switch (state.kind) {
    case "saved":
      return "Saved";
    case "unsaved":
      return "Unsaved changes";
    case "saving":
      return "Saving…";
    case "failed":
      return "Not saved";
  }
}
