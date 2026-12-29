// Shared layout building blocks. Screens use these so headings, empty states and field labels
// look and read the same everywhere. Kept small on purpose: no state, no data.
import type { ReactNode } from "react";
import styles from "./blocks.module.css";

/** Screen heading with a short description and, optionally, the one main action. */
export function PageHeader({ title, subtitle, action }: { title: string; subtitle?: string; action?: ReactNode }) {
  return (
    <header className={styles.header}>
      <div>
        <h1 className={styles.title}>{title}</h1>
        {subtitle && <p className={styles.subtitle}>{subtitle}</p>}
      </div>
      {action}
    </header>
  );
}

/** What an empty area is for, and the next step. Replaces bare "nothing here" text. */
export function EmptyState({ title, text, action }: { title: string; text: string; action?: ReactNode }) {
  return (
    <div className={styles.empty} role="status">
      <h2 className={styles.emptyTitle}>{title}</h2>
      <p className={styles.emptyText}>{text}</p>
      {action}
    </div>
  );
}

/** A labelled control. The label is always visible, so no control depends on placeholder text. */
export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className={styles.field}>
      <span>{label}</span>
      {children}
      {hint && <span className={styles.hint}>{hint}</span>}
    </label>
  );
}

/**
 * A button that opens a related record (a strategy, player profile, clip or screen).
 * Renders as a text-styled control so it reads as a link, but stays a button for keyboard use.
 */
export function RecordLink({ label, onOpen, disabled }: { label: string; onOpen?: (() => void) | undefined; disabled?: boolean | undefined }) {
  return (
    <button type="button" className={styles.recordLink} onClick={onOpen} disabled={disabled || !onOpen}>
      {label}
    </button>
  );
}
