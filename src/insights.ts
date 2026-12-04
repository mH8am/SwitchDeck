// How ranks, bans, decay and times are worded and compared.
import type { Account, Game, Rank } from "./api";
import { t } from "./i18n";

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
  if (minutes < 1) return t("ago.now");
  if (minutes < 60) return t("ago.min", { n: minutes });
  const hours = Math.round(minutes / 60);
  return hours < 48 ? t("ago.hours", { n: hours }) : t("ago.days", { n: Math.round(hours / 24) });
}

export function banLines(a: Account, now = Date.now()): string[] {
  return a.info.bans
    .filter((b) => b.until_ms === null || b.until_ms > now)
    .map((b) => {
      const where = b.scope === "lol" ? t("ban.lol") : b.scope;
      if (b.until_ms === null) return t("ban.permanent", { where });
      const hours = Math.ceil((b.until_ms - now) / 3_600_000);
      return hours < 48 ? t("ban.hours", { where, n: hours }) : t("ban.days", { where, n: Math.ceil(hours / 24) });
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
  return ([[t("decay.solo"), d.solo_days], [t("decay.flex"), d.flex_days]] as const).flatMap(([queue, banked]) => {
    if (banked === null) return [];
    const days = Math.max(0, banked - passed);
    const text = days === 0 ? t("decay.now", { queue }) : days === 1 ? t("decay.one", { queue }) : t("decay.many", { queue, n: days });
    return [{ text, urgent: days <= 3, days }];
  });
}

const DECAYS = /^(diamond|master|grandmaster|challenger)/i;

/** Says why there is no decay countdown. `null` when there is one, or LoL is not relevant. */
export function decayNote(a: Account): string | null {
  const d = a.info.decay;
  if (d && (d.solo_days !== null || d.flex_days !== null)) return null;
  if (!a.info.lol && !a.games.includes("league_of_legends")) return null;
  if (d) return t("decay.below");
  if (a.info.lol && !DECAYS.test(a.info.lol.name)) return t("decay.solo_below");
  return t("decay.not_read");
}

// ---- Sorting by rank ----
const TIERS = [
  "iron", "bronze", "silver", "gold", "platinum", "emerald", "diamond",
  "ascendant", "immortal", "master", "grandmaster", "challenger", "radiant",
];
const DIVISIONS: Record<string, number> = { iv: 1, iii: 2, ii: 3, i: 4, "4": 1, "3": 2, "2": 3, "1": 4 };

/** A number that orders ranks from any game: tier, then division, then points. Unranked = -1. */
export function rankScore(r: Rank | null): number {
  if (!r) return -1;
  const [tierWord, division] = r.name.toLowerCase().split(/\s+/);
  const tier = TIERS.indexOf(tierWord);
  if (tier < 0) return -1;
  const points = parseInt(r.points ?? "", 10) || 0;
  return tier * 10_000 + (DIVISIONS[division ?? ""] ?? 4) * 1_000 + Math.min(points, 999);
}

/** The account's best known rank: its main game first, then any. */
export function bestRank(a: Account): Rank | null {
  const main = a.default_game ? rankOf(a, a.default_game) : null;
  if (main) return main;
  return [a.info.lol, a.info.tft, a.info.valorant].filter(Boolean).sort((x, y) => rankScore(y) - rankScore(x))[0] ?? null;
}
