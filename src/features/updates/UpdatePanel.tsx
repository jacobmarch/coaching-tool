import { useState } from "react";
import { updateApi, type AvailableUpdate } from "../../services/updateApi";
import { Button } from "../../ui/Button";

type State =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "current" }
  | { kind: "available"; update: AvailableUpdate }
  | { kind: "installing"; update: AvailableUpdate }
  | { kind: "error"; message: string };

function errorText(e: unknown): string {
  return e instanceof Error ? e.message : "The update check failed.";
}

/** Checks GitHub for a newer build and installs it on request. Workspace data is kept by the installer. */
export function UpdatePanel() {
  const [state, setState] = useState<State>({ kind: "idle" });

  async function check() {
    setState({ kind: "checking" });
    try {
      const update = await updateApi.check();
      setState(update ? { kind: "available", update } : { kind: "current" });
    } catch (e) {
      setState({ kind: "error", message: `Could not check for updates. ${errorText(e)}` });
    }
  }

  async function install(update: AvailableUpdate) {
    setState({ kind: "installing", update });
    try {
      await updateApi.installAndRestart();
    } catch (e) {
      setState({ kind: "error", message: `The update did not install. ${errorText(e)} Your workspace was not changed by this attempt.` });
    }
  }

  return (
    <section style={{ display: "grid", gap: 8, color: "#a0a7b4" }} aria-label="Updates">
      <h3 style={{ margin: 0, color: "#e8eaed", fontSize: 15 }}>Updates</h3>
      <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
        <Button onClick={check} disabled={state.kind === "checking" || state.kind === "installing"}>
          Check for updates
        </Button>
        {state.kind === "checking" && <span>Checking…</span>}
        {state.kind === "current" && <span>This version is up to date.</span>}
        {(state.kind === "available" || state.kind === "installing") && (
          <>
            <span>Version {state.update.version} is available.</span>
            <Button
              variant="primary"
              onClick={() => install(state.update)}
              disabled={state.kind === "installing"}
            >
              {state.kind === "installing" ? "Installing…" : "Install and restart"}
            </Button>
          </>
        )}
      </div>
      {state.kind === "available" && state.update.notes && (
        <p style={{ margin: 0, whiteSpace: "pre-wrap" }}>{state.update.notes}</p>
      )}
      {state.kind === "error" && <p role="alert" style={{ margin: 0, color: "#ff8a80" }}>{state.message}</p>}
    </section>
  );
}
