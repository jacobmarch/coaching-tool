// Shared form controls. Select and DateField replace the browser's native pop-ups with lists
// and calendars styled like the rest of the app. Both report changes the same way as a native
// control (onChange with an event whose target.value holds the new value), so call sites only
// swap the tag name.
import {
  Children,
  isValidElement,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ChangeEvent,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";
import styles from "./controls.module.css";

const FLIP_SPACE = 280;

function textOf(node: ReactNode): string {
  return typeof node === "string" || typeof node === "number" ? String(node) : "";
}

type OptionItem = { value: string; label: ReactNode; disabled: boolean };

function readOptions(children: ReactNode): OptionItem[] {
  const out: OptionItem[] = [];
  Children.forEach(children, (child) => {
    if (!isValidElement<{ value?: string; children?: ReactNode; disabled?: boolean }>(child)) return;
    const value = child.props.value ?? textOf(child.props.children);
    out.push({ value: String(value), label: child.props.children, disabled: !!child.props.disabled });
  });
  return out;
}

/**
 * Places a pop-up in the page, below its trigger, or above it when there is not enough room.
 * The pop-up is rendered in document.body so no scrolling container can clip it.
 */
function placePopup(trigger: HTMLElement | null, width?: number): CSSProperties {
  const r = trigger?.getBoundingClientRect();
  if (!r) return {};
  const w = width ?? r.width;
  const left = Math.max(8, Math.min(r.left, window.innerWidth - w - 8));
  const flip = window.innerHeight - r.bottom < FLIP_SPACE && r.top > FLIP_SPACE;
  // At least as wide as the trigger, grows to fit its longest option, and never past the window edge.
  const style: CSSProperties = {
    position: "fixed",
    left,
    minWidth: w,
    maxWidth: Math.max(w, window.innerWidth - left - 8),
    zIndex: 60,
  };
  if (flip) style.bottom = window.innerHeight - r.top + 4;
  else style.top = r.bottom + 4;
  return style;
}

/** Keeps a pop-up's position in step with its trigger while it is open. */
function usePopupPosition(open: boolean, trigger: RefObject<HTMLElement | null>, width?: number) {
  const [pos, setPos] = useState<CSSProperties>({});
  useLayoutEffect(() => {
    if (!open) return;
    const update = () => setPos(placePopup(trigger.current, width));
    update();
    window.addEventListener("scroll", update, true);
    window.addEventListener("resize", update);
    return () => {
      window.removeEventListener("scroll", update, true);
      window.removeEventListener("resize", update);
    };
  }, [open, trigger, width]);
  return pos;
}

type CommonProps = {
  id?: string;
  name?: string;
  disabled?: boolean;
  className?: string;
  style?: CSSProperties;
  "aria-label"?: string;
  "aria-invalid"?: boolean;
};

export type SelectProps = CommonProps & {
  value: string | number;
  onChange: (e: ChangeEvent<HTMLSelectElement>) => void;
  children: ReactNode;
};

export function Select({ value, onChange, children, disabled, id, className, style, name, ...rest }: SelectProps) {
  const options = readOptions(children);
  const current = String(value);
  const selectedIndex = options.findIndex((o) => o.value === current);
  const selected = selectedIndex >= 0 ? options[selectedIndex] : undefined;
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const rootRef = useRef<HTMLDivElement>(null);
  const btnRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const listId = useId();
  const pos = usePopupPosition(open, btnRef);

  const openList = () => {
    if (disabled) return;
    setActive(Math.max(0, selectedIndex));
    setOpen(true);
  };

  const commit = (i: number) => {
    const o = options[i];
    if (!o || o.disabled) return;
    onChange({ target: { value: o.value } } as unknown as ChangeEvent<HTMLSelectElement>);
    setOpen(false);
    btnRef.current?.focus();
  };

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (!rootRef.current?.contains(t) && !listRef.current?.contains(t)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  // Scroll only the list so the active option stays visible; never the page.
  useEffect(() => {
    const list = listRef.current;
    const el = list?.children[active] as HTMLElement | undefined;
    if (!list || !el) return;
    if (el.offsetTop < list.scrollTop) list.scrollTop = el.offsetTop;
    else if (el.offsetTop + el.offsetHeight > list.scrollTop + list.clientHeight) {
      list.scrollTop = el.offsetTop + el.offsetHeight - list.clientHeight;
    }
  }, [open, active]);

  const onKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (disabled) return;
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openList();
      }
      return;
    }
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setActive((i) => Math.min(options.length - 1, i + 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        setActive((i) => Math.max(0, i - 1));
        break;
      case "Home":
        e.preventDefault();
        setActive(0);
        break;
      case "End":
        e.preventDefault();
        setActive(options.length - 1);
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        commit(active);
        break;
      case "Escape":
        e.preventDefault();
        setOpen(false);
        break;
      case "Tab":
        setOpen(false);
        break;
    }
  };

  return (
    <div ref={rootRef} className={`${styles.select} ${className ?? ""}`} style={style} data-ui="select">
      <button
        ref={btnRef}
        type="button"
        id={id}
        name={name}
        role="combobox"
        aria-label={rest["aria-label"]}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-activedescendant={open ? `${listId}-${active}` : undefined}
        aria-invalid={rest["aria-invalid"] || undefined}
        disabled={disabled}
        data-open={open || undefined}
        className={styles.trigger}
        onClick={() => (open ? setOpen(false) : openList())}
        onKeyDown={onKey}
      >
        <span className={selected ? styles.value : styles.placeholder}>
          {selected ? selected.label : "Choose"}
        </span>
        <span aria-hidden className={styles.chevron} />
      </button>
      {open && createPortal(
        <ul ref={listRef} id={listId} role="listbox" aria-label={rest["aria-label"]} className={styles.list} style={pos}>
          {options.map((o, i) => (
            <li
              key={`${o.value}-${i}`}
              id={`${listId}-${i}`}
              role="option"
              aria-selected={i === selectedIndex}
              aria-disabled={o.disabled || undefined}
              data-value={o.value}
              data-active={i === active || undefined}
              className={styles.option}
              onMouseEnter={() => setActive(i)}
              onMouseDown={(e) => {
                e.preventDefault();
                commit(i);
              }}
            >
              {o.label}
            </li>
          ))}
        </ul>,
        document.body,
      )}
    </div>
  );
}

const pad = (n: number) => String(n).padStart(2, "0");
const toIso = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
function fromIso(s: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  return m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : null;
}
const WEEKDAYS = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

export type DateFieldProps = CommonProps & {
  value: string;
  onChange: (e: ChangeEvent<HTMLInputElement>) => void;
};

export function DateField({ value, onChange, disabled, id, className, style, name, ...rest }: DateFieldProps) {
  const parsed = fromIso(value);
  const [open, setOpen] = useState(false);
  const [cursor, setCursor] = useState<Date>(() => parsed ?? new Date());
  const rootRef = useRef<HTMLDivElement>(null);
  const btnRef = useRef<HTMLButtonElement>(null);
  const calRef = useRef<HTMLDivElement>(null);
  const cursorDayRef = useRef<HTMLButtonElement>(null);
  const pos = usePopupPosition(open, btnRef, 264);

  const openCal = () => {
    if (disabled) return;
    setCursor(fromIso(value) ?? new Date());
    setOpen(true);
  };

  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) btnRef.current?.focus();
  };

  const emit = (v: string) => onChange({ target: { value: v } } as unknown as ChangeEvent<HTMLInputElement>);
  const choose = (d: Date) => {
    emit(toIso(d));
    close(true);
  };

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (!rootRef.current?.contains(t) && !calRef.current?.contains(t)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  useEffect(() => {
    if (open) cursorDayRef.current?.focus({ preventScroll: true });
  }, [open, cursor]);

  const shift = (days: number) => setCursor((c) => new Date(c.getFullYear(), c.getMonth(), c.getDate() + days));
  const shiftMonth = (months: number) =>
    setCursor((c) => new Date(c.getFullYear(), c.getMonth() + months, Math.min(c.getDate(), 28)));

  const onTriggerKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (!open && (e.key === "ArrowDown" || e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      openCal();
    }
  };

  const onCalKey = (e: KeyboardEvent<HTMLDivElement>) => {
    switch (e.key) {
      case "ArrowLeft": e.preventDefault(); shift(-1); break;
      case "ArrowRight": e.preventDefault(); shift(1); break;
      case "ArrowUp": e.preventDefault(); shift(-7); break;
      case "ArrowDown": e.preventDefault(); shift(7); break;
      case "PageUp": e.preventDefault(); shiftMonth(-1); break;
      case "PageDown": e.preventDefault(); shiftMonth(1); break;
      case "Escape": e.preventDefault(); close(true); break;
      case "Tab": setOpen(false); break;
    }
  };

  const first = new Date(cursor.getFullYear(), cursor.getMonth(), 1);
  const daysInMonth = new Date(cursor.getFullYear(), cursor.getMonth() + 1, 0).getDate();
  const cells: (number | null)[] = [
    ...Array.from({ length: first.getDay() }, () => null),
    ...Array.from({ length: daysInMonth }, (_, i) => i + 1),
  ];
  const todayIso = toIso(new Date());

  return (
    <div ref={rootRef} className={`${styles.select} ${className ?? ""}`} style={style} data-ui="date">
      <button
        ref={btnRef}
        type="button"
        id={id}
        name={name}
        aria-label={rest["aria-label"]}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-invalid={rest["aria-invalid"] || undefined}
        disabled={disabled}
        data-open={open || undefined}
        className={styles.trigger}
        onClick={() => (open ? close(true) : openCal())}
        onKeyDown={onTriggerKey}
      >
        <span className={parsed ? styles.value : styles.placeholder}>
          {parsed ? parsed.toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" }) : "Pick a date"}
        </span>
        <svg aria-hidden className={styles.calIcon} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
          <rect x="3" y="4.5" width="18" height="16.5" rx="2.5" />
          <path d="M3 9.5h18M8 2.5v4M16 2.5v4" />
        </svg>
      </button>
      {open && createPortal(
        <div
          ref={calRef}
          role="dialog"
          aria-label="Choose a date"
          className={styles.calendar}
          style={pos}
          onKeyDown={onCalKey}
        >
          <div className={styles.calHead}>
            <button type="button" className={styles.calNav} aria-label="Previous month" onClick={() => shiftMonth(-1)}>‹</button>
            <strong>{cursor.toLocaleDateString(undefined, { month: "long", year: "numeric" })}</strong>
            <button type="button" className={styles.calNav} aria-label="Next month" onClick={() => shiftMonth(1)}>›</button>
          </div>
          <div className={styles.grid} role="grid">
            {WEEKDAYS.map((w) => (
              <span key={w} aria-hidden className={styles.weekday}>{w}</span>
            ))}
            {cells.map((day, i) => {
              if (day === null) return <span key={`b${i}`} />;
              const date = new Date(cursor.getFullYear(), cursor.getMonth(), day);
              const iso = toIso(date);
              const isCursor = day === cursor.getDate();
              return (
                <button
                  key={iso}
                  ref={isCursor ? cursorDayRef : undefined}
                  type="button"
                  tabIndex={isCursor ? 0 : -1}
                  aria-label={iso}
                  aria-selected={iso === value}
                  data-today={iso === todayIso || undefined}
                  data-selected={iso === value || undefined}
                  className={styles.day}
                  onClick={() => choose(date)}
                  onFocus={() => setCursor(date)}
                >
                  {day}
                </button>
              );
            })}
          </div>
          <div className={styles.calFoot}>
            <button type="button" className={styles.linkButton} onClick={() => choose(new Date())}>Today</button>
            {value && (
              <button type="button" className={styles.linkButton} onClick={() => { emit(""); close(true); }}>Clear</button>
            )}
          </div>
        </div>,
        document.body,
      )}
    </div>
  );
}

export type CheckboxProps = {
  checked: boolean;
  onChange: (e: ChangeEvent<HTMLInputElement>) => void;
  children: ReactNode;
  disabled?: boolean;
  id?: string;
  name?: string;
};

export function Checkbox({ checked, onChange, children, disabled, id, name }: CheckboxProps) {
  return (
    <label className={styles.check} data-disabled={disabled || undefined}>
      <input type="checkbox" id={id} name={name} checked={checked} disabled={disabled} onChange={onChange} />
      <span>{children}</span>
    </label>
  );
}

export type TextFieldProps = CommonProps & {
  value: string;
  onChange: (e: ChangeEvent<HTMLInputElement>) => void;
  placeholder?: string;
  type?: "text" | "search" | "email" | "url" | "number";
};

export function TextField({ value, onChange, placeholder, type = "text", disabled, id, className, style, name, ...rest }: TextFieldProps) {
  return (
    <input
      id={id}
      name={name}
      type={type}
      value={value}
      placeholder={placeholder}
      onChange={onChange}
      disabled={disabled}
      aria-label={rest["aria-label"]}
      aria-invalid={rest["aria-invalid"] || undefined}
      className={className}
      style={style}
    />
  );
}
