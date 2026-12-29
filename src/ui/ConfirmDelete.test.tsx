import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { ConfirmDelete, type PendingDelete } from "./ConfirmDelete";

const base = (over: Partial<PendingDelete> = {}): PendingDelete => ({
  title: "Delete Ren?",
  lines: ["1 roster place will be removed.", "This cannot be undone."],
  blocked: null,
  confirmLabel: "Delete player",
  run: vi.fn(async () => {}),
  ...over,
});

describe("ConfirmDelete", () => {
  afterEach(cleanup);
  it("lists what goes and runs the delete only on the danger button", async () => {
    const pending = base();
    const onClose = vi.fn();
    render(<ConfirmDelete pending={pending} onClose={onClose} onError={vi.fn()} />);
    expect(screen.getByText("1 roster place will be removed.")).toBeTruthy();
    expect(pending.run).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Delete player" }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(pending.run).toHaveBeenCalledTimes(1);
  });

  it("offers no delete when the record is in use, and shows the reason", () => {
    render(
      <ConfirmDelete
        pending={base({ blocked: "Ren is used by 3 saved records. Keeping the player protects that data." })}
        onClose={vi.fn()}
        onError={vi.fn()}
      />,
    );
    expect(screen.getByRole("alert").textContent).toContain("used by 3 saved records");
    expect(screen.queryByRole("button", { name: "Delete player" })).toBeNull();
  });

  it("reports a failed delete and does not claim success", async () => {
    const onError = vi.fn();
    const onClose = vi.fn();
    const pending = base({ run: vi.fn(async () => { throw new Error("nope"); }) });
    render(<ConfirmDelete pending={pending} onClose={onClose} onError={onError} />);
    fireEvent.click(screen.getByRole("button", { name: "Delete player" }));
    await waitFor(() => expect(onError).toHaveBeenCalledWith("nope"));
  });
});
