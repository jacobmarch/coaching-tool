// Tells the shell that the strategy list changed outside it (for example after an import),
// so the Playbook list reloads without a restart.

export const STRATEGIES_CHANGED_EVENT = "coach:strategies-changed";

export function notifyStrategiesChanged(): void {
  window.dispatchEvent(new Event(STRATEGIES_CHANGED_EVENT));
}
