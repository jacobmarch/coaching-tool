import { useEffect, useReducer, useState } from "react";
import type { StrategySummary, Side } from "../contracts/types";
import { isWireError, strategyApi } from "../services/strategyApi";
import { StrategyEditor } from "../features/playbook/StrategyEditor";
import { Button } from "../ui/Button";
import { initialTabs, reduceTabs } from "./tabs";
import { filterPalette, moveHighlight } from "./palette";
import { FilmRoom } from "../features/film/FilmRoom";
import { RosterScreen } from "../features/roster/RosterScreen";
import { BoardView } from "../features/tactical/BoardView";
import { CompositionsScreen } from "../features/compositions/CompositionsScreen";
import { QuickEntry } from "../features/matches/QuickEntry";
import { NotesScreen } from "../features/notes/NotesScreen";
import { BackupPanel } from "../features/backup/BackupPanel";
import { RecoveryScreen } from "../features/backup/RecoveryScreen";
import { startupApi, type StartupFailure } from "../services/startupApi";
import styles from "./App.module.css";

const SESSION_KEY = "coach.session.v1";
/** Reserved tab ID for the Film Room. Strategy IDs always start with "str_", so no clash. */
const FILM_ROOM_TAB = "film_room";
const ROSTER_TAB = "roster";
const COMPS_TAB = "compositions";
const MATCHES_TAB = "matches";
const NOTES_TAB = "notes";
const BACKUP_TAB = "backup";
/** Screens that are not strategies. Listed in the sidebar in the order a coach uses them. */
const WORKSPACE_ITEMS: { id: string; label: string; hint: string }[] = [
  { id: MATCHES_TAB, label: "Matches", hint: "Record results and rounds" },
  { id: FILM_ROOM_TAB, label: "Film Room", hint: "Review VODs against notes" },
  { id: NOTES_TAB, label: "Notes", hint: "Scouting notes and ideas" },
  { id: ROSTER_TAB, label: "Roster", hint: "Teams, seasons and players" },
  { id: COMPS_TAB, label: "Compositions", hint: "Agent comps and imports" },
  { id: BACKUP_TAB, label: "Backup", hint: "Copies and restore" },
];
const WORKSPACE_LABEL = Object.fromEntries(WORKSPACE_ITEMS.map((item) => [item.id, item.label]));
/** Board tabs use the id `board:<strategy id>`. */
const BOARD_PREFIX = "board:";

interface SavedSession {
  openIds: string[];
  activeId: string | null;
  sidebarOpen: boolean;
}

function loadSession(): SavedSession {
  try {
    const raw = window.localStorage.getItem(SESSION_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<SavedSession>;
      return {
        openIds: Array.isArray(parsed.openIds) ? parsed.openIds.filter((x): x is string => typeof x === "string") : [],
        activeId: typeof parsed.activeId === "string" ? parsed.activeId : null,
        sidebarOpen: parsed.sidebarOpen !== false,
      };
    }
  } catch {
    // A corrupt preference must never block startup; fall back to defaults.
  }
  return { openIds: [], activeId: null, sidebarOpen: true };
}

function Workspace() {
  const [saved] = useState(loadSession);
  const [tabs, dispatch] = useReducer(reduceTabs, initialTabs, () => ({
    openIds: saved.openIds,
    activeId: saved.activeId,
  }));
  const [sidebarOpen, setSidebarOpen] = useState(saved.sidebarOpen);
  const [strategies, setStrategies] = useState<StrategySummary[] | null>(null);
  const [listError, setListError] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteQuery, setPaletteQuery] = useState("");
  const [paletteIndex, setPaletteIndex] = useState(0);

  const refresh = async () => {
    try {
      setStrategies(await strategyApi.list());
      setListError(null);
    } catch (e: unknown) {
      setListError(isWireError(e) ? e.message : "Could not load strategies.");
    }
  };

  useEffect(() => {
    void refresh();
  }, []);

  // Persist the session: open tabs, active tab and sidebar state. Panel sizes come later.
  useEffect(() => {
    window.localStorage.setItem(
      SESSION_KEY,
      JSON.stringify({ openIds: tabs.openIds, activeId: tabs.activeId, sidebarOpen }),
    );
  }, [tabs, sidebarOpen]);

  const createStrategy = async (side: Side = "attack") => {
    try {
      const created = await strategyApi.create({
        name: "Untitled strategy",
        map: "",
        side,
        objective: "",
        noteMarkdown: "",
      });
      dispatch({ type: "open", id: created.id });
      await refresh();
    } catch (e: unknown) {
      setListError(isWireError(e) ? e.message : "Could not create the strategy.");
    }
  };

  // Scoped shortcuts. Ctrl+N creates, Ctrl+B toggles the sidebar, Ctrl+W closes the active tab.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key === "k") {
        e.preventDefault();
        setPaletteQuery("");
        setPaletteIndex(0);
        setPaletteOpen(true);
      } else if (key === "n") {
        e.preventDefault();
        void createStrategy();
      } else if (key === "b") {
        e.preventDefault();
        setSidebarOpen((open) => !open);
      } else if (key === "w") {
        e.preventDefault();
        dispatch({ type: "closeActive" });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // createStrategy only uses stable setters and dispatch, so binding once is correct.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const paletteItems = filterPalette(
    (strategies ?? []).map((s) => ({ id: s.id, title: s.name, detail: `${s.map || "No map"} · ${s.side}` })),
    paletteQuery,
  );

  const openFromPalette = (id: string) => {
    dispatch({ type: "open", id });
    setPaletteOpen(false);
  };

  const titleOf = (id: string) =>
    WORKSPACE_LABEL[id] ??
    (id.startsWith(BOARD_PREFIX)
      ? `Board: ${strategies?.find((x) => x.id === id.slice(BOARD_PREFIX.length))?.name ?? "strategy"}`
      : (strategies?.find((s) => s.id === id)?.name ?? "Strategy"));

  return (
    <div className={styles.shell} data-sidebar={sidebarOpen ? "open" : "closed"}>
      {sidebarOpen && (
        <nav className={styles.sidebar} aria-label="Main">
          <div className={styles.section}>
            <h2 className={styles.sectionTitle}>Workspace</h2>
            <ul className={styles.list}>
              {WORKSPACE_ITEMS.map((item) => (
                <li key={item.id}>
                  <button
                    type="button"
                    className={styles.item}
                    aria-current={tabs.activeId === item.id ? "true" : undefined}
                    onClick={() => dispatch({ type: "open", id: item.id })}
                  >
                    <span className={styles.itemName}>{item.label}</span>
                    <span className={styles.itemMeta}>{item.hint}</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
          <div className={styles.section}>
            <div className={styles.sectionHeader}>
              <h2 className={styles.sectionTitle}>Playbook</h2>
              <Button variant="primary" onClick={() => void createStrategy()}>New strategy</Button>
            </div>
            {listError && <p role="alert" className={styles.error}>{listError}</p>}
            {strategies === null && !listError && <p className={styles.muted}>Loading…</p>}
            {strategies?.length === 0 && <p className={styles.muted}>No strategies yet. Create one to start.</p>}
            <ul className={styles.list}>
            {strategies?.map((s) => (
              <li key={s.id}>
                <button
                  type="button"
                  className={styles.item}
                  aria-current={tabs.activeId === s.id ? "true" : undefined}
                  onClick={() => dispatch({ type: "open", id: s.id })}
                >
                  <span className={styles.itemName}>{s.name}</span>
                  <span className={styles.itemMeta}>{s.map || "No map"} · {s.side}</span>
                </button>
              </li>
            ))}
            </ul>
          </div>
        </nav>
      )}
      {paletteOpen && (
        <div className={styles.paletteScrim} onMouseDown={() => setPaletteOpen(false)}>
          <div
            role="dialog"
            aria-modal="true"
            aria-label="Open a strategy"
            className={styles.palette}
            onMouseDown={(e) => e.stopPropagation()}
            onKeyDown={(e) => {
              if (e.key === "Escape") setPaletteOpen(false);
              if (e.key === "ArrowDown") setPaletteIndex((i) => moveHighlight(i, 1, paletteItems.length));
              if (e.key === "ArrowUp") setPaletteIndex((i) => moveHighlight(i, -1, paletteItems.length));
              if (e.key === "Enter" && paletteItems[paletteIndex]) openFromPalette(paletteItems[paletteIndex].id);
            }}
          >
            <input
              autoFocus
              aria-label="Search strategies"
              placeholder="Open a strategy…"
              value={paletteQuery}
              onChange={(e) => {
                setPaletteQuery(e.target.value);
                setPaletteIndex(0);
              }}
            />
            <ul role="listbox" aria-label="Matches">
              {paletteItems.map((item, i) => (
                <li
                  key={item.id}
                  role="option"
                  aria-selected={i === paletteIndex}
                  className={styles.paletteItem}
                  data-highlight={i === paletteIndex ? "true" : undefined}
                  onMouseEnter={() => setPaletteIndex(i)}
                  onClick={() => openFromPalette(item.id)}
                >
                  <span>{item.title}</span>
                  <span className={styles.itemMeta}>{item.detail}</span>
                </li>
              ))}
            </ul>
            {paletteItems.length === 0 && <p className={styles.muted}>No strategies match.</p>}
          </div>
        </div>
      )}
      <div className={styles.workArea}>
        <div className={styles.tabBar}>
          <Button
            onClick={() => setSidebarOpen((open) => !open)}
            aria-expanded={sidebarOpen}
            title="Toggle the sidebar (Ctrl+B)"
          >
            {sidebarOpen ? "Hide sidebar" : "Show sidebar"}
          </Button>
          <div className={styles.tabList} role="tablist" aria-label="Open tabs">
          {tabs.openIds.length === 0 && <span className={styles.tabHint}>Open a screen or strategy from the sidebar</span>}
          {tabs.openIds.map((id) => (
            <div key={id} className={styles.tab} data-active={tabs.activeId === id ? "true" : undefined}>
              <button
                type="button"
                role="tab"
                aria-selected={tabs.activeId === id}
                className={styles.tabTitle}
                onClick={() => dispatch({ type: "activate", id })}
              >
                {titleOf(id)}
              </button>
              <button
                type="button"
                className={styles.tabClose}
                aria-label={`Close ${titleOf(id)}`}
                onClick={() => dispatch({ type: "close", id })}
              >
                ×
              </button>
            </div>
          ))}
          </div>
        </div>
        <main className={styles.main}>
          {tabs.activeId === FILM_ROOM_TAB ? (
            <FilmRoom />
          ) : tabs.activeId === ROSTER_TAB ? (
            <RosterScreen />
          ) : tabs.activeId === COMPS_TAB ? (
            <CompositionsScreen />
          ) : tabs.activeId === MATCHES_TAB ? (
            <QuickEntry />
          ) : tabs.activeId === NOTES_TAB ? (
            <NotesScreen />
          ) : tabs.activeId === BACKUP_TAB ? (
            <BackupPanel />
          ) : tabs.activeId?.startsWith(BOARD_PREFIX) ? (
            <BoardView key={tabs.activeId} strategyId={tabs.activeId.slice(BOARD_PREFIX.length)} />
          ) : tabs.activeId ? (
            // Only the active document is mounted. Its editor flushes pending edits on unmount.
            <StrategyEditor key={tabs.activeId} id={tabs.activeId} onOpenBoard={(sid) => dispatch({ type: "open", id: BOARD_PREFIX + sid })} />
          ) : (
            <div className={styles.emptyState}>
              <h1 className={styles.emptyTitle}>What do you want to work on?</h1>
              <p className={styles.muted}>Pick a screen in the sidebar, open a strategy from the playbook, or press Ctrl+N to create one.</p>
              <div className={styles.emptyActions}>
                <Button variant="primary" onClick={() => dispatch({ type: "open", id: MATCHES_TAB })}>Record a match</Button>
                <Button onClick={() => void createStrategy()}>New strategy</Button>
              </div>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}

/** Opens the recovery screen when the workspace could not open at launch. */
export function App() {
  const [failure, setFailure] = useState<StartupFailure | null | undefined>(undefined);
  useEffect(() => {
    startupApi
      .status()
      .then((f) => setFailure(f))
      .catch(() => setFailure(null));
  }, []);
  if (failure === undefined) return null;
  if (failure) return <RecoveryScreen failure={failure} />;
  return <Workspace />;
}
