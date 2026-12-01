import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Game = "valorant" | "league_of_legends" | "tft" | "runeterra";

export interface Account {
  id: string;
  label: string;
  username: string;
  default_game: Game | null;
  color: string | null;
  riot_id: string | null;
  region: string | null;
  info: AccountInfo;
}

export interface Rank {
  name: string;
  points: string | null;
  wins: number | null;
  losses: number | null;
  fetched_at: number;
}

export interface AccountInfo {
  lol: Rank | null;
  tft: Rank | null;
  valorant: Rank | null;
  bans: { scope: string; until_ms: number | null }[];
  decay: { solo_days: number | null; flex_days: number | null; read_at: number } | null;
  checked_at: number | null;
}

export interface AccountInput {
  label: string;
  username: string;
  password: string | null;
  default_game: Game | null;
  color: string | null;
  riot_id: string | null;
  region: string | null;
}

export interface Settings {
  launch_game_after_login: boolean;
  show_on_logout: boolean;
  has_pin: boolean;
  has_valorant_key: boolean;
  usage_stats: boolean;
}

export interface Snapshot {
  accounts: Account[];
  settings: Settings;
  autostart: boolean;
  locked: boolean;
  platform: string;
}

export interface SessionStatus {
  client_running: boolean;
  signed_in: boolean;
  username: string | null;
  riot_id: string | null;
}

export interface Progress {
  account_id: string;
  step: string;
  message: string;
}

export interface AppError {
  kind: string;
  message: string;
}

export const api = {
  state: () => invoke<Snapshot>("get_state"),
  unlock: (pin: string) => invoke<void>("unlock", { pin }),
  add: (input: AccountInput) => invoke<Account>("add_account", { input }),
  update: (id: string, input: AccountInput) => invoke<Account>("update_account", { id, input }),
  remove: (id: string) => invoke<void>("delete_account", { id }),
  reorder: (ids: string[]) => invoke<void>("reorder_accounts", { ids }),
  switchTo: (id: string, launch?: boolean) => invoke<void>("switch_account", { id, launch }),
  refreshRanks: (id: string) => invoke<{ account: Account; problems: string[] }>("refresh_ranks", { id }),
  setValorantKey: (key: string) => invoke<void>("set_valorant_key", { key }),
  cancel: () => invoke<void>("cancel_switch"),
  status: () => invoke<SessionStatus>("riot_status"),
  saveSettings: (s: { launchGameAfterLogin: boolean; showOnLogout: boolean; autostart: boolean; usageStats: boolean }) =>
    invoke<Settings>("update_settings", s),
  setPin: (current: string, newPin: string | null) => invoke<void>("set_pin", { current, newPin }),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
};

export interface UpdateInfo {
  current: string;
  latest: string;
  available: boolean;
  mandatory: boolean;
  message: string | null;
}

export const events = {
  onAccountsChanged: (f: () => void) => listen("accounts://changed", () => f()),
  onSession: (f: (s: SessionStatus) => void) => listen<SessionStatus>("riot://session", (e) => f(e.payload)),
  onProgress: (f: (p: Progress) => void) => listen<Progress>("riot://progress", (e) => f(e.payload)),
  onLoggedOut: (f: () => void) => listen("riot://logged-out", () => f()),
  onUpdateProgress: (f: (p: { downloaded: number; total: number | null }) => void) =>
    listen<{ downloaded: number; total: number | null }>("update://progress", (e) => f(e.payload)),
};

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as AppError).message);
  return String(e);
}
