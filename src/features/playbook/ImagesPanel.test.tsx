import { render, screen, waitFor, fireEvent, cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it, vi, beforeEach } from "vitest";
import { ImagesPanel } from "./ImagesPanel";

const api = vi.hoisted(() => ({
  images: vi.fn(),
  attachImage: vi.fn(),
}));

vi.mock("../../services/strategyApi", () => ({
  strategyApi: api,
  isWireError: () => false,
}));

const pic = {
  id: "ast_1",
  strategyId: "str_1",
  sha256: "a".repeat(64),
  bytes: 2048,
  width: 1920,
  height: 1080,
  displayName: "ascent.png",
  createdAtMs: 1,
};

describe("ImagesPanel", () => {
  afterEach(() => cleanup());
  beforeEach(() => {
    api.images.mockReset();
    api.attachImage.mockReset();
  });

  it("lists attached pictures with their size", async () => {
    api.images.mockResolvedValue([pic]);
    render(<ImagesPanel strategyId="str_1" />);
    expect(await screen.findByText(/ascent\.png · 1920×1080 · 2 KB/)).toBeTruthy();
  });

  it("says when nothing is attached", async () => {
    api.images.mockResolvedValue([]);
    render(<ImagesPanel strategyId="str_1" />);
    expect(await screen.findByText("No images attached.")).toBeTruthy();
  });

  it("refreshes the list after a picture is attached, and does nothing when the dialog is cancelled", async () => {
    api.images.mockResolvedValueOnce([]).mockResolvedValueOnce([pic]);
    api.attachImage.mockResolvedValueOnce(null);
    render(<ImagesPanel strategyId="str_1" />);
    await screen.findByText("No images attached.");
    fireEvent.click(screen.getByRole("button", { name: "Attach PNG…" }));
    await waitFor(() => expect(api.attachImage).toHaveBeenCalledWith("str_1"));
    expect(api.images).toHaveBeenCalledTimes(1);

    api.attachImage.mockResolvedValueOnce(pic);
    fireEvent.click(screen.getByRole("button", { name: "Attach PNG…" }));
    expect(await screen.findByText(/ascent\.png/)).toBeTruthy();
  });
});
