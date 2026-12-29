import { fireEvent, screen, waitFor } from "@testing-library/react";

/**
 * Opens the shared Select with the given accessible name and picks the option with this value.
 * Waits for the option, since options can arrive after the data loads.
 */
export async function pickOption(name: string, value: string) {
  const trigger = screen.getByRole("combobox", { name });
  await waitFor(() => {
    if (trigger.getAttribute("aria-expanded") !== "true") fireEvent.click(trigger);
    const option = document.querySelector(`[role="listbox"] [data-value="${CSS.escape(value)}"]`);
    if (!option) throw new Error(`No option "${value}" in "${name}" yet`);
    fireEvent.mouseDown(option);
  });
}
