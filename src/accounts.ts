// The account grid, the detail panel, switching, and the add/edit dialog.
import { api, events, type Account, type AccountInput, type Game, type SessionStatus } from "./api";
import { $, el } from "./dom";
import { GAMES, gameIcon, playableOn } from "./games";
import { errorText, t, type Key } from "./i18n";
import { ago, banLines, bestRank, canLookUp, decayLines, decayNote, rankOf, rankScore, rankText, ranksAreStale } from "./insights";
import { selected, store, type SortBy } from "./store";
import { toast } from "./toast";

// Game logos for the sidebar. Vite turns these imports into URLs of real files (see vite.config.ts).
/** The sidebar icon: the game's logo as a one-colour shape that takes the button's text colour, or a grid for "All". */
function filterIcon(id: Game | "all"): HTMLElement {
  if (id !== "all") return gameIcon(id);
  const grid = el("span", "glyph grid-glyph");
  grid.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="3" width="8" height="8" rx="1.5"/><rect x="13" y="3" width="8" height="8" rx="1.5"/><rect x="3" y="13" width="8" height="8" rx="1.5"/><rect x="13" y="13" width="8" height="8" rx="1.5"/></svg>';
  return grid;
}

/** Which of the four progress dots each backend step lights up. */
const STEP_INDEX: Record<string, number> = {
  starting: 0, signing_out: 0, preparing: 0, signing_in: 1, verifying: 2, waiting_user: 2, launching: 3, done: 4,
};

export const gameName = (g: Game) => t(`game.${g}` as Key);
const shortGameName = (g: Game) => (g === "valorant" ? t("game.valorant") : t(`game.short.${g}` as Key));
const accountColor = (a: Account) => a.color ?? "#ff4655";
const initial = (a: Account) => Array.from(a.label.trim())[0] ?? "?";
const isActive = (a: Account) =>
  !!store.session?.signed_in && store.session.username?.toLowerCase() === a.username.toLowerCase();

function paintArt(node: HTMLElement, a: Account) {
  node.style.setProperty("--c", accountColor(a));
  node.textContent = initial(a);
}

/** Redraws filters, grid and detail from the store. */
export function renderAll() {
  renderFilters();
  render();
}

function renderFilters() {
  const ids: (Game | "all")[] = ["all", ...GAMES.filter((g) => store.snapshot.accounts.some((a) => a.games.includes(g)))];
  const buttons = ids.map((id) => {
    const b = el("button", "rail-btn");
    b.type = "button";
    b.setAttribute("aria-pressed", String(store.filter === id));
    b.append(filterIcon(id), id === "all" ? t("filter.all") : shortGameName(id));
    b.addEventListener("click", () => {
      store.filter = id;
      renderAll();
    });
    return b;
  });
  $("filters").replaceChildren(...buttons);
}

function sorted(list: Account[]): Account[] {
  const by: Record<SortBy, ((a: Account, b: Account) => number) | null> = {
    custom: null,
    name: (a, b) => a.label.localeCompare(b.label),
    last_played: (a, b) => (b.info.last_played ?? 0) - (a.info.last_played ?? 0),
    rank: (a, b) => rankScore(bestRank(b)) - rankScore(bestRank(a)),
  };
  const compare = by[store.sort];
  return compare ? [...list].sort(compare) : list;
}

function visibleAccounts() {
  const query = $<HTMLInputElement>("search").value.trim().toLowerCase();
  return sorted(
    store.snapshot.accounts.filter(
      (a) =>
        (store.filter === "all" || a.games.includes(store.filter)) &&
        `${a.label} ${a.username} ${a.notes ?? ""} ${a.games.map(gameName).join(" ")}`.toLowerCase().includes(query),
    ),
  );
}

export function render() {
  const shown = visibleAccounts();
  // Reordering only makes sense in your own order with nothing filtered out.
  const canReorder = store.sort === "custom" && shown.length === store.snapshot.accounts.length;
  const tiles = shown.map((acc) => {
    const li = el("li", "tile");
    li.tabIndex = 0;
    li.dataset.id = acc.id;
    li.draggable = canReorder;
    li.setAttribute("aria-selected", String(acc.id === store.selectedId));
    const art = el("div", "art");
    paintArt(art, acc);
    const info = el("div", "info");
    const rank = acc.default_game ? rankOf(acc, acc.default_game) : null;
    info.append(el("strong", "", acc.label), el("span", "", acc.default_game ? gameName(acc.default_game) : acc.username));
    if (rank) info.append(el("span", "rank", rankText(rank)));
    li.append(art, info);
    const flags = el("div", "badges");
    if (isActive(acc)) flags.append(el("div", "badge", t("tile.signed_in")));
    if (banLines(acc).length) flags.append(el("div", "badge ban", t("tile.banned")));
    const soonest = decayLines(acc).sort((a, b) => a.days - b.days)[0];
    if (soonest) flags.append(el("div", `badge decay${soonest.urgent ? " urgent" : ""}`, t("tile.decay", { days: soonest.days })));
    li.append(flags);
    li.addEventListener("click", () => select(acc.id));
    li.addEventListener("dblclick", () => void doSwitch(acc));
    li.addEventListener("keydown", (e) => {
      if (e.key === "Enter") void doSwitch(acc);
      if (e.key === " ") {
        e.preventDefault();
        select(acc.id);
      }
    });
    if (canReorder) addDrag(li);
    return li;
  });
  $("accounts").replaceChildren(...tiles);
  $("accounts").classList.toggle("hidden", tiles.length === 0);

  const none = store.snapshot.accounts.length === 0;
  $("empty").classList.toggle("hidden", tiles.length > 0);
  $("empty-title").textContent = none ? t("empty.welcome") : t("empty.none");
  $("empty-text").textContent = none ? t("empty.welcome_text") : t("empty.none_text");
  $("empty-add").classList.toggle("hidden", !none);
  renderDetail();
}

export function select(id: string) {
  store.selectedId = id;
  localStorage.setItem("selected", id);
  // Update in place so a double-click still lands on the same element.
  document.querySelectorAll<HTMLElement>(".tile").forEach((n) => n.setAttribute("aria-selected", String(n.dataset.id === id)));
  renderDetail();
}

export function renderDetail() {
  const acc = selected();
  $("detail").classList.toggle("hidden", !acc);
  $("detail-none").classList.toggle("hidden", !!acc);
  if (!acc) return;
  paintArt($("detail-art"), acc);
  $("detail-name").textContent = acc.label;
  $("detail-user").textContent = acc.username + (isActive(acc) ? t("detail.signed_in_now") : "");
  $("detail-game").textContent = acc.default_game ? gameName(acc.default_game) : t("detail.no_game");
  $("detail-notes").textContent = acc.notes ?? "";
  $("detail-notes").classList.toggle("hidden", !acc.notes);
  renderInsights(acc);
  renderGameButtons(acc);
  for (const id of ["signin-only", "edit", "delete"]) $<HTMLButtonElement>(id).disabled = store.busy;
}

/** One square button per game: sign in and start that game. The account's main game is marked. */
function renderGameButtons(acc: Account) {
  const buttons = GAMES.filter((g) => acc.games.includes(g) && playableOn(g, store.snapshot.platform)).map((game) => {
    const main = game === acc.default_game;
    const label = main ? t("detail.play_main", { game: gameName(game) }) : t("detail.play_game", { game: gameName(game) });
    const b = el("button", `game-btn${main ? " main" : ""}`);
    b.type = "button";
    b.dataset.game = game;
    b.title = label;
    b.setAttribute("aria-label", label);
    b.disabled = store.busy;
    b.append(gameIcon(game));
    b.addEventListener("click", () => void doSwitch(acc, game));
    return b;
  });
  $("play-games").replaceChildren(...buttons);
}

function renderInsights(acc: Account) {
  const alerts = [
    ...banLines(acc).map((text) => el("div", "alert ban", text)),
    ...decayLines(acc).map((d) => el("div", `alert decay${d.urgent ? " urgent" : ""}`, d.text)),
  ];
  const note = decayNote(acc);
  if (note) alerts.push(el("div", "alert", note));
  const problem = store.rankProblems.get(acc.id);
  if (problem) alerts.push(el("div", "alert fail", t("detail.rank_failed", { ago: ago(problem.at), reason: problem.reason })));
  $("detail-alerts").replaceChildren(...alerts);

  // Valorant ranks need a HenrikDev key, which is hidden for now: show the row only if one is saved.
  const games = (["league_of_legends", "tft", "valorant"] as const).filter((g) => g !== "valorant" || rankOf(acc, g));
  const rows = games.flatMap((game) => {
    const rank = rankOf(acc, game);
    const record = rank?.wins != null && rank.losses != null ? ` (${rank.wins}W ${rank.losses}L)` : "";
    const value = el("dd", rank ? "" : "muted", rank ? rankText(rank) + record : "—");
    return [el("dt", "", game === "league_of_legends" ? "LoL" : game === "tft" ? "TFT" : "Valorant"), value];
  });
  $("detail-ranks").replaceChildren(...rows);

  const times = [acc.info.lol, acc.info.tft, acc.info.valorant].flatMap((r) => (r ? [r.fetched_at] : []));
  const lines = [
    acc.info.last_played ? t("detail.last_played", { ago: ago(acc.info.last_played) }) : t("detail.never_played"),
    !canLookUp(acc)
      ? t("detail.need_id")
      : times.length
        ? t("detail.ranks_updated", { ago: ago(Math.min(...times)) })
        : t("detail.ranks_not_loaded"),
    acc.info.checked_at ? t("detail.bans_checked", { ago: ago(acc.info.checked_at) }) : t("detail.bans_on_sign_in"),
  ];
  $("detail-updated").textContent = lines.join(" · ");
  const button = $<HTMLButtonElement>("refresh");
  button.disabled = !canLookUp(acc) || store.refreshing.has(acc.id);
  button.textContent = store.refreshing.has(acc.id) ? t("detail.refreshing") : t("detail.refresh");
}

// ---- Ranks ----

/** `quiet` refreshes run in the background: failures show in the panel, not as a toast. */
export async function refreshRanks(id: string, quiet = false) {
  if (store.refreshing.has(id)) return;
  store.refreshing.add(id);
  renderDetail();
  try {
    const { account, problems } = await api.refreshRanks(id);
    store.snapshot.accounts = store.snapshot.accounts.map((a) => (a.id === id ? account : a));
    if (problems.length) {
      store.rankProblems.set(id, { reason: problems.join(" · "), at: Date.now() });
      if (!quiet) toast(problems.join(" · "));
    } else {
      store.rankProblems.delete(id);
    }
  } catch (e) {
    store.rankProblems.set(id, { reason: errorText(e), at: Date.now() });
    if (!quiet) toast(errorText(e));
  } finally {
    store.refreshing.delete(id);
    render();
  }
}

/** One account at a time, with a pause, to be gentle with the rank services. */
let sweeping = false;
export async function refreshStaleRanks() {
  if (sweeping || store.snapshot.locked) return;
  sweeping = true;
  try {
    for (const { id } of store.snapshot.accounts.filter((a) => ranksAreStale(a))) {
      await refreshRanks(id, true);
      await new Promise((done) => setTimeout(done, 2500));
    }
  } finally {
    sweeping = false;
  }
}

// ---- Switching ----
// The window and the tray both switch through the backend, which reports
// switch://started and switch://finished; the progress overlay follows those.

let startedHere = false;

function showProgress(step: string, fallback: string) {
  const at = STEP_INDEX[step] ?? 0;
  [...$("steps").children].forEach((li, i) => (li.className = i < at ? "done" : i === at ? "now" : ""));
  const key = `step.${step}` as Key;
  $("progress-text").textContent = step in STEP_INDEX ? t(key) : fallback;
}

function onStarted(id: string) {
  startedHere = true;
  const acc = store.snapshot.accounts.find((a) => a.id === id);
  store.busy = true;
  renderDetail();
  if (acc) {
    paintArt($("progress-art"), acc);
    $("progress-title").textContent = t("progress.switching", { name: acc.label });
  }
  showProgress("starting", "");
  $("progress").classList.remove("hidden");
  $("cancel-switch").focus();
}

async function onFinished(ok: boolean, id: string, error: unknown) {
  store.busy = false;
  $("progress").classList.add("hidden");
  const acc = store.snapshot.accounts.find((a) => a.id === id);
  if (ok) toast(t("toast.signed_in", { name: acc?.label ?? "" }), "info");
  else if (error) toast(errorText(error));
  setSession(await api.status());
}

/** `launch`: a game to start, "none" to only sign in, or nothing for the main game (when that setting is on). */
export async function doSwitch(acc: Account, launch?: Game | "none") {
  if (store.busy) return;
  select(acc.id);
  toast(null);
  startedHere = false;
  try {
    await api.switchTo(acc.id, launch);
  } catch (e) {
    // Errors after the start arrive through switch://finished; these are the ones before it.
    if (!startedHere) toast(errorText(e));
  }
}

export function setSession(s: SessionStatus) {
  store.session = s;
  const node = $("session");
  if (!s.client_running) node.textContent = t("session.closed");
  else if (!s.signed_in) node.textContent = t("session.signed_out");
  else node.textContent = t("session.signed_in", { name: s.riot_id ?? s.username ?? t("session.unknown") });
  node.dataset.state = s.signed_in ? "in" : s.client_running ? "out" : "off";
  if (store.snapshot) render();
}

// ---- Drag to reorder ----
let dragged: HTMLElement | null = null;
function addDrag(li: HTMLElement) {
  li.addEventListener("dragstart", () => (dragged = li));
  li.addEventListener("dragover", (e) => {
    e.preventDefault();
    if (!dragged || dragged === li) return;
    const after = e.offsetX > li.offsetWidth / 2;
    li.parentElement!.insertBefore(dragged, after ? li.nextSibling : li);
  });
  li.addEventListener("dragend", async () => {
    dragged = null;
    const ids = [...$("accounts").children].map((c) => (c as HTMLElement).dataset.id!);
    try {
      await api.reorder(ids);
      await reload();
    } catch (e) {
      toast(errorText(e));
    }
  });
}

// ---- Add / edit dialog ----
let editingId: string | null = null;

/** The games the dialog offers: only the ones that can run on this computer. */
const dialogGames = () => GAMES.filter((g) => playableOn(g, store.snapshot.platform));
const pickedGames = (form: HTMLFormElement) =>
  [...form.querySelectorAll<HTMLInputElement>('input[name="games"]:checked')].map((i) => i.value as Game);

/** The main game can only be one of the games the account plays. */
function fillMainGame(form: HTMLFormElement, keep: Game | null) {
  const select = (form.elements as any).default_game as HTMLSelectElement;
  const none = el("option", "", t("account.game_none"));
  none.value = "";
  select.replaceChildren(
    none,
    ...pickedGames(form).map((g) => {
      const o = el("option", "", gameName(g));
      o.value = g;
      return o;
    }),
  );
  select.value = keep && pickedGames(form).includes(keep) ? keep : "";
}

function fillGameToggles(form: HTMLFormElement, picked: Game[]) {
  $("account-games").replaceChildren(
    ...dialogGames().map((game) => {
      const label = el("label", "game-toggle");
      label.dataset.game = game;
      label.title = gameName(game);
      const box = el("input");
      box.type = "checkbox";
      box.name = "games";
      box.value = game;
      box.checked = picked.includes(game);
      box.addEventListener("change", () => {
        const select = (form.elements as any).default_game as HTMLSelectElement;
        box.setCustomValidity("");
        fillMainGame(form, (select.value as Game) || null);
      });
      label.append(box, gameIcon(game), el("span", "game-toggle-name", gameName(game)));
      return label;
    }),
  );
}

export function openAccountDialog(acc?: Account) {
  const form = $<HTMLFormElement>("account-form");
  editingId = acc?.id ?? null;
  form.reset();
  $("account-title").textContent = acc ? t("account.edit") : t("account.add");
  $("password-hint").classList.toggle("hidden", !acc);
  const f = form.elements as any;
  f.password.required = !acc;
  // A new account starts with no game ticked: choosing is part of adding it.
  fillGameToggles(form, acc?.games ?? []);
  fillMainGame(form, acc?.default_game ?? null);
  if (acc) {
    f.label.value = acc.label;
    f.username.value = acc.username;
    f.color.value = accountColor(acc);
    f.riot_id.value = acc.riot_id ?? "";
    f.region.value = acc.region ?? "";
    f.notes.value = acc.notes ?? "";
  }
  $<HTMLDialogElement>("account-dialog").showModal();
}

export async function doDelete(acc: Account) {
  if (!confirm(t("detail.delete_confirm", { name: acc.label }))) return;
  try {
    await api.remove(acc.id);
    await reload();
  } catch (e) {
    toast(errorText(e));
  }
}

let reload: () => Promise<void> = async () => {};

export function initAccounts(reloadState: () => Promise<void>) {
  reload = reloadState;
  const form = $<HTMLFormElement>("account-form");
  const dialog = $<HTMLDialogElement>("account-dialog");
  const withSelected = (f: (a: Account) => void) => () => {
    const acc = selected();
    if (acc) f(acc);
  };
  $("signin-only").addEventListener("click", withSelected((a) => void doSwitch(a, "none")));
  $("edit").addEventListener("click", withSelected((a) => openAccountDialog(a)));
  $("delete").addEventListener("click", withSelected((a) => void doDelete(a)));
  $("refresh").addEventListener("click", withSelected((a) => void refreshRanks(a.id)));
  $("cancel-switch").addEventListener("click", () => void api.cancel());
  $("search").addEventListener("input", render);
  const sortSelect = $<HTMLSelectElement>("sort");
  sortSelect.value = store.sort;
  sortSelect.addEventListener("change", () => {
    store.sort = sortSelect.value as SortBy;
    localStorage.setItem("sort", store.sort);
    render();
  });

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    const fd = new FormData(form);
    const games = pickedGames(form);
    if (games.length === 0) {
      const first = form.querySelector<HTMLInputElement>('input[name="games"]');
      first?.setCustomValidity(t("account.games_required"));
      first?.reportValidity();
      return;
    }
    const input: AccountInput = {
      label: String(fd.get("label")),
      username: String(fd.get("username")),
      password: String(fd.get("password")) || null,
      default_game: (String(fd.get("default_game")) || null) as Game | null,
      games,
      color: String(fd.get("color")),
      riot_id: String(fd.get("riot_id")) || null,
      region: String(fd.get("region")) || null,
      notes: String(fd.get("notes")) || null,
    };
    try {
      const saved = editingId ? await api.update(editingId, input) : await api.add(input);
      form.reset(); // don't keep the password in the DOM
      dialog.close();
      store.selectedId = saved.id;
      store.filter = "all";
      await reload();
      if (canLookUp(saved)) void refreshRanks(saved.id);
    } catch (err) {
      dialog.close();
      toast(errorText(err));
    }
  });
  $("account-cancel").addEventListener("click", () => {
    form.reset();
    dialog.close();
  });
  $("add").addEventListener("click", () => openAccountDialog());
  $("empty-add").addEventListener("click", () => openAccountDialog());

  events.onProgress((p) => showProgress(p.step, p.message));
  events.onSwitchStarted(onStarted);
  events.onSwitchFinished((r) => void onFinished(r.ok, r.id, r.error));
  events.onSession(setSession);
}
