import { invoke } from "@tauri-apps/api/core";

/** Deletes for records that had none. Each one refuses with a reason when another record uses it. */
export const deleteApi = {
  observation: (id: string) => invoke<void>("observation_delete", { id }),
  practicePlan: (planId: string) => invoke<void>("practice_delete_plan", { planId }),
  objective: (id: string) => invoke<void>("objective_delete", { id }),
  composition: (id: string) => invoke<void>("comp_delete", { id }),
  strategy: (id: string) => invoke<void>("strategy_delete", { id }),
  attempt: (id: string) => invoke<void>("attempt_delete", { id }),
  /** Hides a strategy from the lists. Its versions and attempts stay. */
  archiveStrategy: (id: string) => invoke<void>("strategy_archive", { id }),
  restoreStrategy: (id: string) => invoke<void>("strategy_restore", { id }),
  archivedStrategies: () => invoke<[string, string][]>("strategy_list_archived"),
};
