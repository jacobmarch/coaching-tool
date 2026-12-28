import { useEffect, useState } from "react";
import type { StrategySummary, Side } from "../contracts/types";
import { isWireError, strategyApi } from "../services/strategyApi";
import { StrategyEditor } from "../features/playbook/StrategyEditor";
import { Button } from "../ui/Button";
import styles from "./App.module.css";

const DEFAULT_MAP = "";
const DEFAULT_SIDE: Side = "attack";

export function App() {
  const [strategies, setStrategies] = useState<StrategySummary[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [listError, setListError] = useState<string | null>(null);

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

  const createStrategy = async () => {
    try {
      const created = await strategyApi.create({
        name: "Untitled strategy",
        map: DEFAULT_MAP,
        side: DEFAULT_SIDE,
        objective: "",
        noteMarkdown: "",
      });
      setSelected(created.id);
      await refresh();
    } catch (e: unknown) {
      setListError(isWireError(e) ? e.message : "Could not create the strategy.");
    }
  };

  // Ctrl+N creates a strategy from anywhere in the workspace.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
        e.preventDefault();
        void createStrategy();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // createStrategy only reads stable setters, so binding once is correct.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className={styles.shell}>
      <nav className={styles.sidebar} aria-label="Playbook">
        <div className={styles.sidebarHeader}>
          <span>Playbook</span>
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
                aria-current={selected === s.id ? "true" : undefined}
                onClick={() => setSelected(s.id)}
              >
                <span className={styles.itemName}>{s.name}</span>
                <span className={styles.itemMeta}>{s.map || "No map"} · {s.side}</span>
              </button>
            </li>
          ))}
        </ul>
      </nav>
      <main className={styles.main}>
        {selected ? (
          <StrategyEditor key={selected} id={selected} />
        ) : (
          <p className={styles.muted}>Select a strategy, or press Ctrl+N to create one.</p>
        )}
      </main>
    </div>
  );
}
