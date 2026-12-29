// Pure document-tab state. The shell holds one of these; tests cover it without rendering.

export interface TabState {
  /** Open document IDs, in tab order. */
  openIds: string[];
  activeId: string | null;
}

export type TabAction =
  | { type: "open"; id: string }
  | { type: "activate"; id: string }
  | { type: "close"; id: string }
  | { type: "closeActive" }
  | { type: "restore"; openIds: string[]; activeId: string | null };

export const initialTabs: TabState = { openIds: [], activeId: null };

export function reduceTabs(state: TabState, action: TabAction): TabState {
  switch (action.type) {
    case "open": {
      const openIds = state.openIds.includes(action.id) ? state.openIds : [...state.openIds, action.id];
      return { openIds, activeId: action.id };
    }
    case "activate":
      return state.openIds.includes(action.id) ? { ...state, activeId: action.id } : state;
    case "close": {
      const index = state.openIds.indexOf(action.id);
      if (index === -1) return state;
      const openIds = state.openIds.filter((id) => id !== action.id);
      if (state.activeId !== action.id) return { openIds, activeId: state.activeId };
      // Closing the active tab moves to its neighbour, the way browsers and editors do.
      const neighbour = openIds[index] ?? openIds[index - 1] ?? null;
      return { openIds, activeId: neighbour };
    }
    case "closeActive":
      return state.activeId ? reduceTabs(state, { type: "close", id: state.activeId }) : state;
    case "restore": {
      const openIds = [...new Set(action.openIds)];
      const activeId = action.activeId && openIds.includes(action.activeId) ? action.activeId : (openIds[0] ?? null);
      return { openIds, activeId };
    }
  }
}
