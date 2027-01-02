import { useEffect, useReducer, useState } from "react";
import type { StrategySummary, Side } from "../contracts/types";
import { isWireError, strategyApi } from "../services/strategyApi";
import { StrategyEditor } from "../features/playbook/StrategyEditor";
import { Button } from "../ui/Button";
import { initialTabs, isScreenId, reduceTabs } from "./tabs";
import { popBack, pushBack } from "./navigation";
import { filterPalette, moveHighlight } from "./palette";
import { FilmRoom } from "../features/film/FilmRoom";
import { AnalyticsScreen } from "../features/analytics/AnalyticsScreen";
import { ProfileScreen } from "../features/development/ProfileScreen";
import { PracticeScreen } from "../features/practice/PracticeScreen";
import { ReconciliationScreen } from "../features/observations/ReconciliationScreen";
import { OPEN_CLIP_EVENT, isClipTarget, type ClipTarget } from "./clipJump";
import { STRATEGIES_CHANGED_EVENT, notifyStrategiesChanged } from "./strategyEvents";
import { KIND_LABELS, searchApi, type SearchHit, type SearchScope } from "../services/searchApi";
import { rosterApi, type Team } from "../services/rosterApi";
import { HomeScreen, type HomeTarget } from "../features/home/HomeScreen";
import { SettingsScreen } from "../features/settings/SettingsScreen";
import { RosterScreen } from "../features/roster/RosterScreen";
import { BoardView } from "../features/tactical/BoardView";
import { CompositionsScreen } from "../features/compositions/CompositionsScreen";
import { QuickEntry } from "../features/matches/QuickEntry";
import { ReplayImportPanel } from "../features/replay/ReplayImportPanel";
import { NotesScreen } from "../features/notes/NotesScreen";
import { BackupPanel } from "../features/backup/BackupPanel";
import { RecoveryScreen } from "../features/backup/RecoveryScreen";
import { startupApi, type StartupFailure } from "../services/startupApi";
import styles from "./App.module.css";
import { Select } from "../ui/controls";
import { UpdateBanner } from "../features/updates/UpdateBanner";

const SESSION_KEY = "coach.session.v1";
/** Reserved tab ID for the Film Room. Strategy IDs always start with "str_", so no clash. */
const FILM_ROOM_TAB = "film_room";
const ROSTER_TAB = "roster";
const COMPS_TAB = "compositions";
const MATCHES_TAB = "matches";
const NOTES_TAB = "notes";
const ANALYTICS_TAB = "analytics";
const PROFILES_TAB = "profiles";
const RECONCILE_TAB = "reconcile";
const BACKUP_TAB = "backup";
const PRACTICE_TAB = "practice";
const HOME_TAB = "home";
const SETTINGS_TAB = "settings";
/**
 * Sidebar sections, in the order a coach moves through them: start, record, review, then
 * the reference material and settings. Each screen lives under exactly one section.
 */
/** Home stands alone at the top. Each group holds one short list; Needs review lives in Film Room, Backup in Settings. */
const NAV_HOME = { id: HOME_TAB, label: "Home", hint: "Next steps and recent work" };
const NAV_GROUPS: { title: string; items: { id: string; label: string; hint: string }[] }[] = [
  {
    title: "Play",
    items: [{ id: MATCHES_TAB, label: "Matches", hint: "Record rounds as they happen" }],
  },
  {
    title: "Review",
    items: [
      { id: FILM_ROOM_TAB, label: "Film Room", hint: "Review VODs, and check items that need review" },
      { id: ANALYTICS_TAB, label: "Analytics", hint: "Trends across matches" },
    ],
  },
  {
    title: "Practice",
    items: [{ id: PRACTICE_TAB, label: "Practice", hint: "Plans and drills" }],
  },
  {
    title: "Players",
    items: [
      { id: ROSTER_TAB, label: "Roster", hint: "Teams, seasons and players" },
      { id: PROFILES_TAB, label: "Profiles", hint: "Players and development" },
    ],
  },
  {
    title: "Settings",
    items: [{ id: SETTINGS_TAB, label: "Settings", hint: "Preferences, backups and restore" }],
  },
];
const SCREEN_LABEL: Record<string, string> = Object.fromEntries(
  [NAV_HOME, ...NAV_GROUPS.flatMap((g) => g.items)].map((item) => [item.id, item.label]),
);
SCREEN_LABEL[COMPS_TAB] = "Compositions";
SCREEN_LABEL[NOTES_TAB] = "Notes";
SCREEN_LABEL[RECONCILE_TAB] = "Needs review";
SCREEN_LABEL[BACKUP_TAB] = "Backup";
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
        // Screens are not tabs any more; older saved sessions may still list them.
        openIds: Array.isArray(parsed.openIds)
          ? parsed.openIds.filter((x): x is string => typeof x === "string" && !isScreenId(x))
          : [],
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
  // Tabs the coach came from through links, most recent last. Back returns to the top entry.
  const [navStack, setNavStack] = useState<string[]>([]);
  // Player whose profile a link asked for. The profile screen reads it when it mounts.
  const [profileTarget, setProfileTarget] = useState<string | null>(null);
  // The note open in Notes, kept here so Back restores it after a link.
  const [noteId, setNoteId] = useState<string | null>(null);
  // The match map open in Matches, kept here so Back restores it after a link.
  const [matchMapId, setMatchMapId] = useState<string | null>(null);
  // The practice plan a link asked for, so Back and links reopen the same plan.
  const [planTarget, setPlanTarget] = useState<string | null>(null);
  // The video open in Film Room, kept here so Back restores it after a link.
  const [filmVideoId, setFilmVideoId] = useState<string | null>(null);
  // A clip opened from an attempt: the target to seek to, and the tab to return to.
  const [clipTarget, setClipTarget] = useState<ClipTarget | null>(null);
  const [returnTab, setReturnTab] = useState<string | null>(null);
  const activeTabId = tabs.activeId;
  useEffect(() => {
    const onOpen = (e: Event) => {
      const detail = (e as CustomEvent<unknown>).detail;
      if (!isClipTarget(detail)) return;
      setReturnTab(activeTabId);
      setNavStack((stack) => pushBack(stack, activeTabId));
      setClipTarget(detail);
      dispatch({ type: "open", id: FILM_ROOM_TAB });
    };
    window.addEventListener(OPEN_CLIP_EVENT, onOpen);
    return () => window.removeEventListener(OPEN_CLIP_EVENT, onOpen);
  }, [activeTabId]);
  const [strategies, setStrategies] = useState<StrategySummary[] | null>(null);
  const [listError, setListError] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteQuery, setPaletteQuery] = useState("");
  const [searchHits, setSearchHits] = useState<SearchHit[]>([]);
  const [searchScopeValue, setSearchScopeValue] = useState("all");
  const [teams, setTeams] = useState<Team[]>([]);
  const [paletteIndex, setPaletteIndex] = useState(0);

  // Tabs for strategies that no longer exist (deleted, or from an old saved session) are dropped.
  useEffect(() => {
    if (strategies === null) return;
    const known = new Set(strategies.map((x) => x.id));
    for (const id of tabs.openIds) {
      if (isScreenId(id)) continue;
      const strategyId = id.startsWith(BOARD_PREFIX) ? id.slice(BOARD_PREFIX.length) : id;
      if (!known.has(strategyId)) dispatch({ type: "close", id });
    }
  }, [strategies]);

  const refresh = async () => {
    try {
      setStrategies(await strategyApi.list());
      setListError(null);
    } catch (e: unknown) {
      setListError(isWireError(e) ? e.message : "Could not load strategies.");
    }
  };

  useEffect(() => {
    const onChanged = () => void refresh();
    window.addEventListener(STRATEGIES_CHANGED_EVENT, onChanged);
    return () => window.removeEventListener(STRATEGIES_CHANGED_EVENT, onChanged);
  }, []);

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

  // Search as the coach types. Each change cancels the pending request, so a late reply never
  // replaces the results for a newer query.
  useEffect(() => {
    const q = paletteQuery.trim();
    if (q === "") {
      setSearchHits([]);
      return;
    }
    let cancelled = false;
    const scope: SearchScope =
      searchScopeValue === "personal"
        ? { scope: "personal" }
        : searchScopeValue.startsWith("team:")
          ? { scope: "team", teamId: searchScopeValue.slice(5) }
          : { scope: "all" };
    const timer = window.setTimeout(() => {
      searchApi
        .global(q, scope)
        .then((hits) => {
          if (!cancelled) setSearchHits(hits);
        })
        .catch(() => {
          if (!cancelled) setSearchHits([]);
        });
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [paletteQuery, searchScopeValue]);

  useEffect(() => {
    if (paletteOpen && teams.length === 0) {
      void rosterApi.listTeams().then(setTeams).catch(() => setTeams([]));
    }
  }, [paletteOpen, teams.length]);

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
  }, []);

  // Palette entries. An empty query lists strategies; a query searches every kind on the server.
  interface PaletteEntry {
    key: string;
    title: string;
    detail: string;
    open: () => void;
  }
  const openTabFromPalette = (id: string) => {
    dispatch({ type: "open", id });
    setPaletteOpen(false);
  };
  const openHit = (hit: SearchHit) => {
    const target =
      hit.kind === "strategy"
        ? hit.id
        : hit.kind === "player" || hit.kind === "observation"
          ? PROFILES_TAB
          : hit.kind === "practice"
            ? PRACTICE_TAB
            : hit.kind === "note"
              ? NOTES_TAB
              : MATCHES_TAB;
    openTabFromPalette(target);
  };
  const paletteItems: PaletteEntry[] =
    paletteQuery.trim() === ""
      ? filterPalette(
          (strategies ?? []).map((s) => ({ id: s.id, title: s.name, detail: `${s.map || "No map"} · ${s.side}` })),
          "",
        ).map((item) => ({ key: `strategy-${item.id}`, title: item.title, detail: item.detail, open: () => openTabFromPalette(item.id) }))
      : searchHits.map((hit) => ({
          key: `${hit.kind}-${hit.id}`,
          title: hit.title,
          detail: [KIND_LABELS[hit.kind], hit.detail && hit.detail !== KIND_LABELS[hit.kind] ? hit.detail : null, hit.scope].filter(Boolean).join(" · "),
          open: () => openHit(hit),
        }));

  /** Opens a record from a link. Back returns to the tab the coach is on now. */
  const openLinked = (id: string, profilePlayerId?: string) => {
    setNavStack((stack) => pushBack(stack, tabs.activeId));
    if (profilePlayerId) setProfileTarget(profilePlayerId);
    dispatch({ type: "open", id });
  };
  /** Opens a clip in Film Room from a link. Back returns to the tab the coach is on now. */
  const openClipLinked = (target: ClipTarget) => {
    setNavStack((stack) => pushBack(stack, tabs.activeId));
    setFilmVideoId(target.videoId);
    setClipTarget(target);
    dispatch({ type: "open", id: FILM_ROOM_TAB });
  };
  const goBack = () => {
    const { stack, target } = popBack(navStack);
    setNavStack(stack);
    if (target) dispatch({ type: "open", id: target });
  };
  const backTarget = navStack[navStack.length - 1] ?? null;

  const titleOf = (id: string) =>
    SCREEN_LABEL[id] ??
    (id.startsWith(BOARD_PREFIX)
      ? `Board: ${strategies?.find((x) => x.id === id.slice(BOARD_PREFIX.length))?.name ?? "strategy"}`
      : (strategies?.find((s) => s.id === id)?.name ?? "Strategy"));

  return (
    <div className={styles.shell} data-sidebar={sidebarOpen ? "open" : "closed"}>
      {sidebarOpen && (
        <nav className={styles.sidebar} aria-label="Main">
          <div className={styles.section}>
            <ul className={styles.list}>
              <li>
                <button
                  type="button"
                  className={styles.item}
                  aria-current={tabs.activeId === HOME_TAB ? "true" : undefined}
                  onClick={() => dispatch({ type: "open", id: HOME_TAB })}
                >
                  <span className={styles.itemName}>{NAV_HOME.label}</span>
                </button>
              </li>
            </ul>
          </div>
          <div className={styles.section}>
            <div className={styles.sectionHeader}>
              <h2 className={styles.sectionTitle}>Plan</h2>
              <Button variant="primary" onClick={() => void createStrategy()}>New strategy</Button>
            </div>
            {listError && <p role="alert" className={styles.error}>{listError}</p>}
            {strategies === null && !listError && <p className={styles.muted}>Loading…</p>}
            {strategies?.length === 0 && <p className={styles.muted}>No strategies yet. Create one to start.</p>}
            <ul className={styles.list}>
              <li>
                <button
                  type="button"
                  className={styles.item}
                  aria-current={tabs.activeId === COMPS_TAB ? "true" : undefined}
                  onClick={() => dispatch({ type: "open", id: COMPS_TAB })}
                >
                  <span className={styles.itemName}>Compositions</span>
                  <span className={styles.itemMeta}>Agent comps and imports</span>
                </button>
              </li>
              <li>
                <button
                  type="button"
                  className={styles.item}
                  aria-current={tabs.activeId === NOTES_TAB ? "true" : undefined}
                  onClick={() => dispatch({ type: "open", id: NOTES_TAB })}
                >
                  <span className={styles.itemName}>Notes</span>
                  <span className={styles.itemMeta}>Scouting notes and ideas</span>
                </button>
              </li>
            </ul>
            <ul className={styles.scrollList}>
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
          {NAV_GROUPS.map((group) => (
            <div key={group.title} className={styles.section}>
              <h2 className={styles.sectionTitle}>{group.title}</h2>
              <ul className={styles.list}>
                {group.items.map((item) => (
                  <li key={item.id}>
                    <button
                      type="button"
                      className={styles.item}
                      aria-current={tabs.activeId === item.id ? "true" : undefined}
                      onClick={() => dispatch({ type: "open", id: item.id })}
                    >
                      <span className={styles.itemName}>{item.label}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          ))}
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
              if (e.key === "Enter" && paletteItems[paletteIndex]) paletteItems[paletteIndex]?.open();
            }}
          >
            <input
              autoFocus
              aria-label="Search"
              placeholder="Search strategies, players, practice and matches…"
              value={paletteQuery}
              onChange={(e) => {
                setPaletteQuery(e.target.value);
                setPaletteIndex(0);
              }}
            />
            <label style={{ display: "flex", gap: 6, alignItems: "center", fontSize: 13, margin: "6px 0" }}>
              Scope
              <Select aria-label="Search scope" value={searchScopeValue} onChange={(e) => setSearchScopeValue(e.target.value)}>
                <option value="all">Everything</option>
                <option value="personal">Personal library</option>
                {teams.map((t) => (
                  <option key={t.id} value={`team:${t.id}`}>Team: {t.name}</option>
                ))}
              </Select>
            </label>
            <ul role="listbox" aria-label="Matches">
              {paletteItems.map((item, i) => (
                <li
                  key={item.key}
                  role="option"
                  aria-selected={i === paletteIndex}
                  className={styles.paletteItem}
                  data-highlight={i === paletteIndex ? "true" : undefined}
                  onMouseEnter={() => setPaletteIndex(i)}
                  onClick={() => item.open()}
                >
                  <span>{item.title}</span>
                  <span className={styles.itemMeta}>{item.detail}</span>
                </li>
              ))}
            </ul>
            {paletteItems.length === 0 && <p className={styles.muted}>Nothing matches.</p>}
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
          {backTarget && (
            <Button onClick={goBack} style={{ whiteSpace: "nowrap" }}>
              ← Back to {titleOf(backTarget)}
            </Button>
          )}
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
          {/* Kept mounted while other tabs are open, so the selected session, the open map,
              unsaved scoreboard text and round drafts survive switching screens. */}
          <div hidden={tabs.activeId !== MATCHES_TAB}>
            <QuickEntry
              onOpenStrategy={(id) => openLinked(id)}
              onOpenClip={openClipLinked}
              initialMapId={matchMapId}
              onSelectMap={setMatchMapId}
            />
            <ReplayImportPanel />
          </div>
          {tabs.activeId === FILM_ROOM_TAB ? (
            <FilmRoom
              target={clipTarget}
              onReturn={returnTab ? () => dispatch({ type: "activate", id: returnTab }) : undefined}
              onOpenStrategy={(id) => openLinked(id)}
              onOpenProfile={(playerId) => openLinked(PROFILES_TAB, playerId)}
              initialVideoId={filmVideoId}
              onSelectVideo={setFilmVideoId}
              onOpenReview={() => dispatch({ type: "open", id: RECONCILE_TAB })}
            />
          ) : tabs.activeId === ROSTER_TAB ? (
            <RosterScreen onOpenProfile={(playerId) => openLinked(PROFILES_TAB, playerId)} />
          ) : tabs.activeId === COMPS_TAB ? (
            <CompositionsScreen />
          ) : tabs.activeId === MATCHES_TAB ? null : tabs.activeId === NOTES_TAB ? (
            <NotesScreen
              initialNoteId={noteId}
              onSelectNote={setNoteId}
              onOpenStrategy={(id) => openLinked(id)}
              onOpenPlayer={(id) => openLinked(PROFILES_TAB, id)}
              onOpenMatchMap={(id) => {
                setMatchMapId(id);
                openLinked(MATCHES_TAB);
              }}
            />
          ) : tabs.activeId === ANALYTICS_TAB ? (
            <AnalyticsScreen />
          ) : tabs.activeId === PROFILES_TAB ? (
            <ProfileScreen
              initialPlayerId={profileTarget}
              onOpenStrategy={(id) => openLinked(id)}
              onOpenClip={openClipLinked}
              onOpenRoster={() => dispatch({ type: "open", id: ROSTER_TAB })}
            />
          ) : tabs.activeId === PRACTICE_TAB ? (
            <PracticeScreen onOpenStrategy={(id) => openLinked(id)} initialPlanId={planTarget} />
          ) : tabs.activeId === HOME_TAB ? (
            <HomeScreen
              onCreateStrategy={() => void createStrategy()}
              onOpen={(target: HomeTarget) => dispatch({ type: "open", id: target.id })}
            />
          ) : tabs.activeId === SETTINGS_TAB ? (
            <SettingsScreen onOpenBackup={() => dispatch({ type: "open", id: BACKUP_TAB })} />
          ) : tabs.activeId === RECONCILE_TAB ? (
            <ReconciliationScreen />
          ) : tabs.activeId === BACKUP_TAB ? (
            <BackupPanel />
          ) : tabs.activeId?.startsWith(BOARD_PREFIX) ? (
            <BoardView key={tabs.activeId} strategyId={tabs.activeId.slice(BOARD_PREFIX.length)} />
          ) : tabs.activeId ? (
            // Only the active document is mounted. Its editor flushes pending edits on unmount.
            <StrategyEditor
              key={tabs.activeId}
              id={tabs.activeId}
              onOpenBoard={(sid) => dispatch({ type: "open", id: BOARD_PREFIX + sid })}
              onSaved={() => void refresh()}
              onOpenClip={openClipLinked}
              onOpenPractice={(planId) => {
                setPlanTarget(planId);
                openLinked(PRACTICE_TAB);
              }}
              onDuplicated={(copyId) => {
                dispatch({ type: "open", id: copyId });
                notifyStrategiesChanged();
              }}
              onDeleted={() => {
                dispatch({ type: "close", id: tabs.activeId ?? "" });
                notifyStrategiesChanged();
              }}
            />
          ) : (
            <div className={styles.emptyState}>
              <h1 className={styles.emptyTitle}>What do you want to work on?</h1>
              <p className={styles.muted}>Pick a screen in the sidebar, open a strategy from the playbook, or press Ctrl+N to create one.</p>
              <div className={styles.emptyActions}>
                <Button variant="primary" onClick={() => dispatch({ type: "open", id: HOME_TAB })}>Open Home</Button>
                <Button onClick={() => dispatch({ type: "open", id: MATCHES_TAB })}>Record a match</Button>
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
  return (
    <>
      <Workspace />
      <UpdateBanner />
    </>
  );
}
