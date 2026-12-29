import { invoke } from "@tauri-apps/api/core";

export type CompKind = "primary" | "alternate";

export interface Slot {
  slotNo: number;
  playerId: string | null;
  agentId: string | null;
}

export interface Composition {
  id: string;
  name: string;
  map: string;
  kind: CompKind;
  patchId: string;
  sourceId: string | null;
  revision: number;
  slots: Slot[];
}

export type Warning =
  | { code: "missingAgent"; slotNo: number }
  | { code: "missingPlayer"; slotNo: number }
  | { code: "duplicateAgent"; agentId: string; slots: number[] }
  | { code: "duplicatePlayer"; playerId: string; slots: number[] }
  | { code: "agentNotInPatch"; slotNo: number; agentId: string };

export interface CompReply {
  composition: Composition;
  warnings: Warning[];
}

export interface AbilityChange {
  removed: string[];
  added: string[];
}

export const compApi = {
  seedSynthetic: () => invoke<boolean>("comp_seed_synthetic"),
  catalog: () => invoke<{ patches: [string, string][]; agents: [string, string, string][] }>("comp_catalog"),
  list: (map: string) => invoke<[string, string, CompKind][]>("comp_list", { map }),
  create: (input: { name: string; map: string; kind: CompKind; patchId: string }) =>
    invoke<string>("comp_create", { input }),
  get: (id: string) => invoke<CompReply>("comp_get", { id }),
  setSlot: (id: string, expectedRevision: number, slotNo: number, playerId: string | null, agentId: string | null) =>
    invoke<CompReply>("comp_set_slot", { id, expectedRevision, slotNo, playerId, agentId }),
  publish: (id: string, expectedRevision: number) => invoke<number>("comp_publish", { id, expectedRevision }),
  copy: (id: string, name: string) => invoke<string>("comp_copy", { id, name }),
  renameAgent: (agentId: string, name: string) => invoke<void>("comp_rename_agent", { agentId, name }),
  importAgents: (text: string) =>
    invoke<{ added: string[]; rejected: { line: number; reason: string }[] }>("comp_import_agents", { text }),
  swapAgent: (id: string, expectedRevision: number, slotNo: number, agentId: string) =>
    invoke<{ composition: Composition; change: AbilityChange }>("comp_swap_agent", { id, expectedRevision, slotNo, agentId }),
};

export function describeWarning(w: Warning, names: Map<string, string>): string {
  switch (w.code) {
    case "missingAgent":
      return `Slot ${w.slotNo} has no agent yet.`;
    case "missingPlayer":
      return `Slot ${w.slotNo} has no player yet.`;
    case "duplicateAgent":
      return `${names.get(w.agentId) ?? "An agent"} is in slots ${w.slots.join(", ")}.`;
    case "duplicatePlayer":
      return `One player is in slots ${w.slots.join(", ")}.`;
    case "agentNotInPatch":
      return `Slot ${w.slotNo}: ${names.get(w.agentId) ?? "this agent"} has no abilities in this patch.`;
  }
}
