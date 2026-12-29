import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/attemptApi", () => ({
  attemptApi: { list: vi.fn().mockResolvedValue([]), add: vi.fn().mockResolvedValue("att_1"), assignVersion: vi.fn() },
}));

import { attemptApi } from "../../services/attemptApi";
import { AttemptsPanel } from "./AttemptsPanel";
import { describeParts } from "./VersionsPanel";
import { pickOption } from "../../testing/pickOption";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = attemptApi as unknown as Record<string, any>;
const versions = [{ id: "ver_1", versionNo: 1, label: "" }];

describe("AttemptsPanel", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("logs an attempt against the chosen version with unknown flags kept as null", async () => {
    render(<AttemptsPanel strategyId="str_x" versions={versions} />);
    await waitFor(() => expect(api.list).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "Log an attempt" }));
    fireEvent.change(screen.getByLabelText("Stage reached"), { target: { value: "Mid" } });
    fireEvent.click(screen.getByRole("button", { name: "Add attempt" }));
    await waitFor(() => expect(api.add).toHaveBeenCalledTimes(1));
    expect(api.add.mock.calls[0][0]).toMatchObject({
      strategyId: "str_x",
      versionId: "ver_1",
      kind: "primary",
      callOrder: 1,
      stageReached: "Mid",
      objectiveAchieved: null,
      siteTaken: null,
    });
  });

  it("logs a free-label attempt with no version", async () => {
    render(<AttemptsPanel strategyId="str_x" versions={versions} />);
    fireEvent.click(screen.getByRole("button", { name: "Log an attempt" }));
    await pickOption("Logged against", "free");
    fireEvent.change(screen.getByLabelText("Free label"), { target: { value: "spontaneous" } });
    fireEvent.click(screen.getByRole("button", { name: "Add attempt" }));
    await waitFor(() => expect(api.add).toHaveBeenCalledTimes(1));
    expect(api.add.mock.calls[0][0]).toMatchObject({ versionId: null, freeLabel: "spontaneous" });
  });
});

describe("describeParts", () => {
  it("says so when a part was not recorded instead of showing a value", () => {
    const lines = describeParts({
      compositionName: null,
      compositionRecorded: false,
      calibrationRecorded: false,
      abilityCount: null,
      boardRecorded: true,
    });
    expect(lines).toContain("Composition: not recorded");
    expect(lines).toContain("Map calibration: not recorded");
    expect(lines).toContain("Ability definitions: not recorded");
  });
});

describe("AttemptsPanel without versions", () => {
  afterEach(() => cleanup());
  it("still lets a spontaneous play be logged and listed with no version published", async () => {
    vi.clearAllMocks();
    render(<AttemptsPanel strategyId="str_x" versions={[]} />);
    expect(await screen.findByText(/No version published yet/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Log an attempt" }));
    expect(api.list).toHaveBeenCalledWith("str_x", "unassigned", null);
    fireEvent.change(screen.getByLabelText("Free label"), { target: { value: "spontaneous" } });
    fireEvent.click(screen.getByRole("button", { name: "Add attempt" }));
    await waitFor(() => expect(api.add).toHaveBeenCalledTimes(1));
    expect(api.add.mock.calls[0][0]).toMatchObject({ versionId: null, freeLabel: "spontaneous" });
  });
});
