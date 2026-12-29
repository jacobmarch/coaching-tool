import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { deleteApi } from "../../services/deleteApi";
import { useCallback, useEffect, useRef, useState } from "react";
import { classifyDraft, clearDraft, readDraft, writeDraft, type DraftRecovery } from "../../services/draftStore";
import { VersionsPanel } from "./VersionsPanel";
import { AttemptsPanel } from "./AttemptsPanel";
import { CompositionLink } from "./CompositionLink";
import { ImagesPanel } from "./ImagesPanel";
import { strategyApi, isWireError } from "../../services/strategyApi";
import { validateDraft, type Side, type Strategy, type StrategyDraft } from "../../contracts/types";
import { reduceSave, saveLabel, type SaveStatus } from "./saveState";
import { Button } from "../../ui/Button";
import styles from "./StrategyEditor.module.css";
import { StrategyUsage } from "./StrategyUsage";
import type { ClipTarget } from "../../shell/clipJump";
import { Select } from "../../ui/controls";

const AUTOSAVE_IDLE_MS = 750;

function draftOf(s: Strategy): StrategyDraft {
  return { name: s.name, map: s.map, side: s.side, objective: s.objective, noteMarkdown: s.noteMarkdown };
}

type SectionKey = "versions" | "attempts" | "usage" | "images";
const SECTIONS: [SectionKey, string][] = [
  ["versions", "Versions"],
  ["attempts", "Attempts"],
  ["usage", "Used in"],
  ["images", "Images"],
];

export function StrategyEditor({
  id,
  onOpenBoard,
  onDuplicated,
  onSaved,
  onOpenClip,
  onOpenPractice,
  onDeleted,
}: {
  id: string;
  /** Called after the strategy is deleted, so the shell can close its tab. */
  onDeleted?: () => void;
  onOpenBoard?: (id: string) => void;
  onDuplicated?: (copyId: string) => void;
  /** Called after each successful save, so lists that show the name stay current. */
  onSaved?: () => void;
  onOpenClip?: ((target: ClipTarget) => void) | undefined;
  onOpenPractice?: ((planId: string) => void) | undefined;
}) {
  const [section, setSection] = useState<SectionKey>("versions");
  const [duplicateError, setDuplicateError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);
  const askDelete = () =>
    setConfirmDelete({
      title: "Delete this strategy?",
      lines: [
        "The draft, its board, its images and its attempt log go.",
        "A strategy with a published version can't be deleted: published versions are kept permanently.",
        "This cannot be undone.",
      ],
      blocked: null,
      confirmLabel: "Delete strategy",
      run: async () => {
        await deleteApi.strategy(id);
        onDeleted?.();
      },
    });
  const archive = async () => {
    try {
      await deleteApi.archiveStrategy(id);
      onDeleted?.();
    } catch (e: unknown) {
      setDuplicateError(e instanceof Error ? e.message : "The strategy could not be archived.");
    }
  };
  const duplicate = async () => {
    setDuplicateError(null);
    try {
      const copy = await strategyApi.duplicate(id);
      onDuplicated?.(copy.id);
    } catch (e: unknown) {
      setDuplicateError(isWireError(e) ? e.message : "Could not duplicate the strategy.");
    }
  };
  const [loaded, setLoaded] = useState<Strategy | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [draft, setDraft] = useState<StrategyDraft | null>(null);
  const [status, setStatus] = useState<SaveStatus | null>(null);
  const [recovery, setRecovery] = useState<DraftRecovery>({ kind: "none" });

  // Refs hold what the save loop needs without re-rendering on every keystroke.
  const revisionRef = useRef(0);
  const draftRef = useRef<StrategyDraft | null>(null);
  const dirtyRef = useRef(false);
  const inFlightRef = useRef(false);
  const timerRef = useRef<number | undefined>(undefined);

  // Load the document. Responses for a previous id are ignored.
  const [reloadTick, setReloadTick] = useState(0);
  useEffect(() => {
    let cancelled = false;
    setLoaded(null);
    setDraft(null);
    setStatus(null);
    setLoadError(null);
    setRecovery({ kind: "none" });
    dirtyRef.current = false;
    strategyApi
      .get(id)
      .then((s) => {
        if (cancelled) return;
        revisionRef.current = s.revision;
        draftRef.current = draftOf(s);
        setLoaded(s);
        setDraft(draftOf(s));
        setStatus({ kind: "saved", revision: s.revision });
        setRecovery(classifyDraft(readDraft(id), s.revision));
      })
      .catch((e: unknown) => {
        if (!cancelled) setLoadError(isWireError(e) ? e.message : "This strategy could not be opened.");
      });
    return () => {
      cancelled = true;
    };
  }, [id, reloadTick]);

  const flush = useCallback(async () => {
    // One write per document at a time. A save that finishes while edits continue loops again.
    if (inFlightRef.current || !dirtyRef.current || !draftRef.current) return;
    const toSave = draftRef.current;
    const errors = validateDraft(toSave);
    if (Object.keys(errors).length > 0) {
      setStatus((s) => (s ? reduceSave(s, { type: "saveFailed", message: Object.values(errors)[0] ?? "Check the fields.", retryable: false }) : s));
      return;
    }
    dirtyRef.current = false;
    inFlightRef.current = true;
    setStatus((s) => (s ? reduceSave(s, { type: "saveStarted" }) : s));
    try {
      const saved = await strategyApi.saveDraft(id, revisionRef.current, toSave);
      revisionRef.current = saved.revision;
      setLoaded(saved);
      // Edits that arrived during the save stay in the local draft, now based on the new revision.
      if (dirtyRef.current && draftRef.current) {
        writeDraft(id, { baseRevision: saved.revision, savedAtMs: Date.now(), draft: draftRef.current });
      } else {
        clearDraft(id);
      }
      setStatus(reduceSave({ kind: "saving", revision: saved.revision }, { type: "saveSucceeded", revision: saved.revision }));
      onSaved?.();
    } catch (e: unknown) {
      dirtyRef.current = true; // keep the text; the user can retry
      const wire = isWireError(e) ? e : { code: "storage" as const, message: "The save did not complete.", retryable: true };
      setStatus((s) =>
        reduceSave(s ?? { kind: "unsaved", revision: revisionRef.current }, {
          type: "saveFailed",
          message: wire.code === "stale_revision"
            ? "This strategy changed in another window. Reopen it to see the newer version."
            : wire.message,
          retryable: wire.retryable,
        }),
      );
    } finally {
      inFlightRef.current = false;
      if (dirtyRef.current) void flush();
    }
  }, [id]);

  const update = (patch: Partial<StrategyDraft>) => {
    setDraft((prev) => {
      if (!prev) return prev;
      const next = { ...prev, ...patch };
      draftRef.current = next;
      writeDraft(id, { baseRevision: revisionRef.current, savedAtMs: Date.now(), draft: next });
      return next;
    });
    dirtyRef.current = true;
    setStatus((s) => (s ? reduceSave(s, { type: "edited" }) : s));
    window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => void flush(), AUTOSAVE_IDLE_MS);
  };

  // Switching tabs unmounts the editor. Push any pending edit out before it goes.
  const flushRef = useRef(flush);
  flushRef.current = flush;
  useEffect(() => {
    return () => {
      if (dirtyRef.current) void flushRef.current();
      window.clearTimeout(timerRef.current);
    };
  }, []);

  // Ctrl+S saves now. Scoped to this editor, so it does not fight other tabs.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        window.clearTimeout(timerRef.current);
        void flush();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [flush]);

  if (loadError) return <p role="alert" className={styles.error}>{loadError}</p>;
  if (!loaded || !draft || !status) return <p className={styles.muted}>Opening strategy…</p>;

  const errors = validateDraft(draft);
  const recoverBanner =
    recovery.kind === "recoverable" ? (
      <div role="alert" className={styles.error} style={{ display: "grid", gap: 6 }}>
        <p>Unsaved edits from {new Date(recovery.stored.savedAtMs).toLocaleString()} were found on this computer.</p>
        <Button onClick={() => {
          setDraft(recovery.stored.draft);
          draftRef.current = recovery.stored.draft;
          dirtyRef.current = true;
          setRecovery({ kind: "none" });
          setStatus((st) => (st ? reduceSave(st, { type: "edited" }) : st));
          window.clearTimeout(timerRef.current);
          timerRef.current = window.setTimeout(() => void flush(), AUTOSAVE_IDLE_MS);
        }}>Recover unsaved edits</Button>
        <Button onClick={() => { clearDraft(id); setRecovery({ kind: "none" }); }}>Discard them</Button>
      </div>
    ) : recovery.kind === "newerRevisionExists" ? (
      <div role="alert" className={styles.error} style={{ display: "grid", gap: 6 }}>
        <p>
          Unsaved edits from revision {recovery.stored.baseRevision} were kept, but this strategy has been saved since
          (now revision {recovery.currentRevision}). They were not applied, so the newer saved text is unchanged.
        </p>
        <label>
          Kept name
          <input aria-label="Kept unsaved name" readOnly value={recovery.stored.draft.name} />
        </label>
        <label>
          Kept note
          <textarea aria-label="Kept unsaved note text" readOnly rows={5} value={recovery.stored.draft.noteMarkdown} />
        </label>
        <Button onClick={() => { clearDraft(id); setRecovery({ kind: "none" }); }}>Discard the kept edits</Button>
      </div>
    ) : null;
  return (
    <form className={styles.editor} onSubmit={(e) => e.preventDefault()} aria-label="Strategy">
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => setDuplicateError(m)} />
      {recoverBanner}
      <header className={styles.header}>
        <h1 className={styles.title}>{loaded.name || "Untitled"}</h1>
        <span role="status" aria-live="polite" className={styles.status} data-kind={status.kind}>
          {saveLabel(status)}
        </span>
        <Button onClick={() => onOpenBoard?.(id)}>Open board</Button>
        <Button onClick={() => void duplicate()}>Duplicate</Button>
        <Button onClick={() => void archive()}>Archive strategy</Button>
        <Button variant="danger" onClick={askDelete}>Delete strategy</Button>
        {status.kind === "failed" && status.retryable && (
          <Button onClick={() => { dirtyRef.current = true; void flush(); }}>Retry save</Button>
        )}
      </header>
      {status.kind === "failed" && <p role="alert" className={styles.error}>{status.message}</p>}
      {duplicateError && <p role="alert" className={styles.error}>{duplicateError}</p>}
      {loaded.copiedFromRevision !== null && (
        <p style={{ margin: 0, color: "#a0a7b4", fontSize: 13 }}>
          Copied from another strategy at its revision {loaded.copiedFromRevision}. Changes here do not affect the original.
        </p>
      )}
      <label className={styles.field}>
        <span>Name</span>
        <input value={draft.name} onChange={(e) => update({ name: e.target.value })} aria-invalid={!!errors.name} />
        {errors.name && <span className={styles.error}>{errors.name}</span>}
      </label>
      <div className={styles.row}>
        <label className={styles.field}>
          <span>Map</span>
          <input value={draft.map} onChange={(e) => update({ map: e.target.value })} />
        </label>
        <label className={styles.field}>
          <span>Side</span>
          <Select value={draft.side} onChange={(e) => update({ side: e.target.value as Side })}>
            <option value="attack">Attack</option>
            <option value="defense">Defense</option>
          </Select>
        </label>
      </div>
      <label className={styles.field}>
        <span>Objective</span>
        <input value={draft.objective} onChange={(e) => update({ objective: e.target.value })} />
      </label>
      <label className={styles.field}>
        <span>Notes (Markdown)</span>
        <textarea rows={14} value={draft.noteMarkdown} onChange={(e) => update({ noteMarkdown: e.target.value })} />
      </label>
      <nav aria-label="Strategy sections" style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 8 }}>
        {SECTIONS.map(([key, label]) => (
          <Button
            key={key}
            variant={section === key ? "primary" : "secondary"}
            aria-pressed={section === key}
            onClick={() => setSection(key)}
          >
            {label}
          </Button>
        ))}
      </nav>
      {section === "versions" && (
        <>
          <CompositionLink
            strategyId={id}
            map={draft.map}
            revision={status.revision}
            compositionId={loaded.compositionId}
            onChanged={() => setReloadTick((t) => t + 1)}
          />
          <VersionsPanel
            strategyId={id}
            revision={status.revision}
            canPublish={status.kind === "saved" && !dirtyRef.current}
            onRestored={() => setReloadTick((t) => t + 1)}
          />
        </>
      )}
      {section === "attempts" && <AttemptsPanelWithVersions strategyId={id} />}
      {section === "usage" && onOpenClip && onOpenPractice && (
        <StrategyUsage strategyId={id} onOpenClip={onOpenClip} onOpenPractice={onOpenPractice} />
      )}
      {section === "images" && <ImagesPanel strategyId={id} />}
    </form>
  );
}

/** Loads the published versions so attempts can be logged against the one actually run. */
function AttemptsPanelWithVersions({ strategyId }: { strategyId: string }) {
  const [versions, setVersions] = useState<{ id: string; versionNo: number; label: string }[]>([]);
  useEffect(() => {
    strategyApi.versions(strategyId).then(setVersions).catch(() => setVersions([]));
  }, [strategyId]);
  return <AttemptsPanel strategyId={strategyId} versions={versions} />;
}
