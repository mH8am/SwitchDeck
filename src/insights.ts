// How ranks, bans and decay are worded.
import type { Account, Game, Rank } from "./api";

const DAY = 86_400_000;
const STALE_AFTER = 30 * 60_000;

export const rankOf = (a: Account, game: Game): Rank | null =>
  game === "valorant" ? a.info.valorant : game === "tft" ? a.info.tft : game === "league_of_legends" ? a.info.lol : null;

export const rankText = (r: Rank) => (r.points ? `${r.name} · ${r.points}` : r.name);

export const canLookUp = (a: Account) => !!a.riot_id && !!a.region;

export function ranksAreStale(a: Account, now = Date.now()) {
  const times = [a.info.lol, a.info.tft, a.info.valorant].map((r) => r?.fetched_at ?? 0);
  return canLookUp(a) && now - Math.max(...times) > STALE_AFTER;
}

export function ago(ms: number, now = Date.now()) {
  const minutes = Math.max(0, Math.round((now - ms) / 60_000));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  return hours < 48 ? `${hours} h ago` : `${Math.round(hours / 24)} days ago`;
}

export function banLines(a: Account, now = Date.now()): string[] {
  return a.info.bans
    .filter((b) => b.until_ms === null || b.until_ms > now)
    .map((b) => {
      const where = b.scope === "lol" ? "League/TFT" : b.scope;
      if (b.until_ms === null) return `${where}: permanently banned`;
      const hours = Math.ceil((b.until_ms - now) / 3_600_000);
      return `${where}: banned for ${hours < 48 ? `${hours} h` : `${Math.ceil(hours / 24)} days`}`;
    });
}

/**
 * Banked days count down by one a day between readings. This is an estimate:
 * games played elsewhere add days we cannot see.
 */
export function decayLines(a: Account, now = Date.now()): { text: string; urgent: boolean; days: number }[] {
  const d = a.info.decay;
  if (!d) return [];
  const passed = Math.floor((now - d.read_at) / DAY);
  return ([["Solo/Duo", d.solo_days], ["Flex", d.flex_days]] as const).flatMap(([queue, banked]) => {
    if (banked === null) return [];
    const days = Math.max(0, banked - passed);
    const text = days === 0 ? `${queue}: may be decaying now` : `${queue}: decay in about ${days} day${days === 1 ? "" : "s"}`;
    return [{ text, urgent: days <= 3, days }];
  });
}

const DECAYS = /^(diamond|master|grandmaster|challenger)/i;

/** Says why there is no decay countdown. `null` when there is one, or LoL is not relevant. */
export function decayNote(a: Account): string | null {
  const d = a.info.decay;
  if (d && (d.solo_days !== null || d.flex_days !== null)) return null;
  if (!a.info.lol && a.default_game !== "league_of_legends") return null;
  if (d) return "No LoL decay: this account is below Diamond.";
  if (a.info.lol && !DECAYS.test(a.info.lol.name)) {
    return "Solo/Duo is below Diamond, so it does not decay. Open League on this account to check Flex.";
  }
  return "Decay not read yet: open League on this account and keep this app running for a minute.";
}
