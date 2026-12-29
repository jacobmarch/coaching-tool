import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { RecordLink } from "./blocks";

describe("RecordLink", () => {
  it("opens the related record when pressed", () => {
    const onOpen = vi.fn();
    render(<RecordLink label="Strategy: Alpha A site push" onOpen={onOpen} />);
    fireEvent.click(screen.getByRole("button", { name: "Strategy: Alpha A site push" }));
    expect(onOpen).toHaveBeenCalledTimes(1);
  });

  it("is disabled when there is nothing to open", () => {
    render(<RecordLink label="Player: open" />);
    expect((screen.getByRole("button", { name: "Player: open" }) as HTMLButtonElement).disabled).toBe(true);
  });
});
