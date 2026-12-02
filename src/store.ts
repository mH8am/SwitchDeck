// State shared between modules. Each module reads it; `refresh()` reloads it from the backend.
import type { Game, SessionStatus, Snapshot } from "./api";

export type SortBy = "custom" | "last_played" | "rank" | "name";

export const store = {
  snapshot: null as unknown as Snapshot,
  session: null as SessionStatus | null,
  filter: "all" as Game | "all",
  sort: (localStorage.getItem("sort") as SortBy | null) ?? "custom",
  selectedId: localStorage.getItem("selected"),
  /** A switch is running (from the window or the tray). */
  busy: false,
  /** Ranks currently loading, and the last failure per account. */
  refreshing: new Set<string>(),
  rankProblems: new Map<string, { reason: string; at: number }>(),
};

export const selected = () => store.snapshot?.accounts.find((a) => a.id === store.selectedId) ?? null;
