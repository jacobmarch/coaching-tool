// The one confirm step for every delete. It lists what the delete removes, and when the record
// is in use it shows why instead of offering a delete. Nothing is removed until the coach presses
// the danger button.
import { useState } from "react";
import { Button } from "./Button";
import { Dialog } from "./dialog";
import styles from "./ui.module.css";

export interface PendingDelete {
  title: string;
  /** Plain sentences: what goes, and what stays. */
  lines: string[];
  /** Set when the delete is refused. The confirm button is then not offered. */
  blocked: string | null;
  confirmLabel: string;
  run: () => Promise<void>;
}

export function ConfirmDelete({
  pending,
  onClose,
  onError,
}: {
  pending: PendingDelete | null;
  onClose: () => void;
  onError: (message: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  const confirm = async () => {
    if (!pending) return;
    setBusy(true);
    try {
      await pending.run();
      onClose();
    } catch (e: unknown) {
      onError(e instanceof Error ? e.message : "The change could not be saved.");
      onClose();
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog open={pending !== null} title={pending?.title ?? "Delete"} onClose={onClose}>
      {pending && (
        <div className={styles.confirmBody}>
          {pending.blocked ? (
            <p role="alert">{pending.blocked}</p>
          ) : (
            <ul>
              {pending.lines.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
          <div>
            <Button onClick={onClose}>Keep it</Button>{" "}
            {!pending.blocked && (
              <Button variant="danger" disabled={busy} onClick={() => void confirm()}>
                {pending.confirmLabel}
              </Button>
            )}
          </div>
        </div>
      )}
    </Dialog>
  );
}
