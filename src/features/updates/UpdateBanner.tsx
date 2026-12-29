import { useEffect, useState } from "react";
import { updateApi, type AvailableUpdate } from "../../services/updateApi";
import { Button } from "../../ui/Button";

/** Waits before the first check so the workspace finishes opening first. */
export const STARTUP_UPDATE_CHECK_DELAY_MS = 5000;

/**
 * Checks for a newer build once, shortly after the app opens. A small notice appears in the corner;
 * nothing is installed until the coach presses the button, so an update never replaces the screen they
 * are working on. Offline or unconfigured checks stay silent.
 */
export function UpdateBanner() {
  const [update, setUpdate] = useState<AvailableUpdate | null>(null);
  const [hidden, setHidden] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      updateApi
        .check()
        .then((found) => {
          if (!cancelled && found) setUpdate(found);
        })
        .catch(() => {
          // No network, or no signed release yet: say nothing at startup.
        });
    }, STARTUP_UPDATE_CHECK_DELAY_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, []);

  if (!update || hidden) return null;

  async function install() {
    setInstalling(true);
    setError(null);
    try {
      await updateApi.installAndRestart();
    } catch (e) {
      setInstalling(false);
      setError(e instanceof Error ? `The update did not install. ${e.message}` : "The update did not install.");
    }
  }

  return (
    <aside
      aria-label="Update available"
      style={{
        position: "fixed",
        right: 16,
        bottom: 16,
        zIndex: 50,
        maxWidth: 360,
        display: "grid",
        gap: 8,
        padding: 14,
        borderRadius: 8,
        background: "#1b2230",
        border: "1px solid #2e3a4f",
        color: "#e8eaed",
        boxShadow: "0 8px 24px rgba(0,0,0,0.35)",
      }}
    >
      <strong style={{ fontSize: 14 }}>Version {update.version} is ready</strong>
      <span style={{ color: "#a0a7b4", fontSize: 13, lineHeight: 1.4 }}>
        The app restarts to finish. Save anything you are editing first.
      </span>
      {error && <span role="alert" style={{ color: "#ff8a80", fontSize: 13 }}>{error}</span>}
      <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
        <Button onClick={() => setHidden(true)} disabled={installing}>Later</Button>
        <Button variant="primary" onClick={install} disabled={installing}>
          {installing ? "Installing…" : "Install and restart"}
        </Button>
      </div>
    </aside>
  );
}
