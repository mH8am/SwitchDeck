// The four Riot games: their order, logos, and where each can be played.
import type { Game } from "./api";
import valorantIcon from "./icons/valorant.png";
import leagueIcon from "./icons/league_of_legends.svg";
import tftIcon from "./icons/tft.svg";
import runeterraIcon from "./icons/runeterra.png";

export const GAMES: Game[] = ["valorant", "league_of_legends", "tft", "runeterra"];

// Vite turns these imports into URLs of real files (see vite.config.ts).
export const GAME_ICON: Record<Game, string> = {
  valorant: valorantIcon,
  league_of_legends: leagueIcon,
  tft: tftIcon,
  runeterra: runeterraIcon,
};

/** Valorant and Legends of Runeterra are not available on macOS. */
export const playableOn = (game: Game, platform: string) => platform === "windows" || (game !== "valorant" && game !== "runeterra");

/** A one-colour game logo that takes the surrounding text colour. */
export function gameIcon(game: Game): HTMLSpanElement {
  const icon = document.createElement("span");
  icon.className = "glyph-mask";
  icon.style.setProperty("--icon", `url("${GAME_ICON[game]}")`);
  icon.setAttribute("aria-hidden", "true");
  return icon;
}
