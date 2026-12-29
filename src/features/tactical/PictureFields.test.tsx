import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { PictureFields } from "./PictureFields";
import type { BoardPicture } from "./board";

const pic: BoardPicture = {
  id: "p1",
  assetSha256: "d".repeat(64),
  widthPx: 80,
  heightPx: 40,
  position: { x: 0.2, y: 0.3 },
  width: 0.25,
};

describe("PictureFields", () => {
  // Tests run without globals, so Testing Library does not clean up between them by itself.
  afterEach(cleanup);

  it("shows the picture as percentages of the board", () => {
    render(<PictureFields pic={pic} onCommit={() => undefined} />);
    expect((screen.getByLabelText("Left (%)") as HTMLInputElement).value).toBe("20.0");
    expect((screen.getByLabelText("Top (%)") as HTMLInputElement).value).toBe("30.0");
    expect((screen.getByLabelText("Width (%)") as HTMLInputElement).value).toBe("25.0");
  });

  it("commits one changed field as a fraction when Enter is pressed", () => {
    const onCommit = vi.fn();
    render(<PictureFields pic={pic} onCommit={onCommit} />);
    const left = screen.getByLabelText("Left (%)");
    fireEvent.change(left, { target: { value: "42" } });
    fireEvent.keyDown(left, { key: "Enter" });
    expect(onCommit).toHaveBeenCalledWith({ position: { x: 0.42, y: 0.3 } });
  });

  it("refuses a value out of range and goes back to the current one", () => {
    const onCommit = vi.fn();
    render(<PictureFields pic={pic} onCommit={onCommit} />);
    const width = screen.getByLabelText("Width (%)") as HTMLInputElement;
    fireEvent.change(width, { target: { value: "140" } });
    fireEvent.blur(width);
    expect(onCommit).not.toHaveBeenCalled();
    expect(width.value).toBe("25.0");
    expect(screen.getByRole("alert").textContent).toContain("from 0 to 100");
  });

  it("does not commit an unchanged field", () => {
    const onCommit = vi.fn();
    render(<PictureFields pic={pic} onCommit={onCommit} />);
    fireEvent.blur(screen.getByLabelText("Top (%)"));
    expect(onCommit).not.toHaveBeenCalled();
  });
});
