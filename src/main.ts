import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/barlow-condensed/500.css";
import "@fontsource/barlow-condensed/600.css";
import "@fontsource/barlow-condensed/700.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import { ago, banLines, canLookUp, decayLines, decayNote, rankOf, rankText, ranksAreStale } from "./insights";
import { api, events, errorMessage, type UpdateInfo, type Account, type AccountInput, type Game, type SessionStatus, type Snapshot } from "./api";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const GAME_LABEL: Record<Game, string> = {
  valorant: "Valorant",
  league_of_legends: "League of Legends",
  tft: "Teamfight Tactics",
  runeterra: "Runeterra",
};

const FILTERS: { id: Game | "all"; label: string; glyph: string }[] = [
  { id: "all", label: "All", glyph: "▦" },
  { id: "valorant", label: "Valorant", glyph: "▼" },
  { id: "league_of_legends", label: "League", glyph: "◆" },
  { id: "tft", label: "TFT", glyph: "⬢" },
  { id: "runeterra", label: "Runeterra", glyph: "✦" },
];

/** Which of the four progress dots each backend step lights up. */
const STEP_INDEX: Record<string, number> = {
  starting: 0, signing_out: 0, preparing: 0, signing_in: 1, verifying: 2, waiting_user: 2, launching: 3, done: 4,
};

let snapshot: Snapshot;
let session: SessionStatus | null = null;
let filter: Game | "all" = "all";
let selectedId: string | null = localStorage.getItem("selected");
let busy = false;
let editingId: string | null = null;

let bannerTimer: number | undefined;
const BANNER_MS = { info: 4000, error: 9000 };
const FADE_MS = 400;

function banner(text: string | null, kind: "error" | "info" = "error") {
  const box = $("banner");
  clearTimeout(bannerTimer);
  box.className = `toast ${kind}` + (text ? "" : " hidden");
  $("banner-text").textContent = text ?? "";
  if (text) scheduleBannerFade(kind);
}

// Fade the toast out after a few seconds; hovering over it keeps it on screen.
function scheduleBannerFade(kind: "error" | "info", delay = BANNER_MS[kind]) {
  const box = $("banner");
  bannerTimer = window.setTimeout(() => {
    if (box.matches(":hover")) return scheduleBannerFade(kind, 2000);
    box.classList.add("leaving");
    bannerTimer = window.setTimeout(() => banner(null), FADE_MS);
  }, delay);
}
$("banner-close").addEventListener("click", () => banner(null));

const accountColor = (a: Account) => a.color ?? "#ff4655";
const initial = (a: Account) => Array.from(a.label.trim())[0] ?? "?";
const isActive = (a: Account) =>
  !!session?.signed_in && session.username?.toLowerCase() === a.username.toLowerCase();
const selected = () => snapshot.accounts.find((a) => a.id === selectedId) ?? null;

function paintArt(el: HTMLElement, a: Account) {
  el.style.setProperty("--c", accountColor(a));
  el.textContent = initial(a);
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text = "") {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = text;
  return node;
}

async function refresh() {
  snapshot = await api.state();
  $("lock").classList.toggle("hidden", !snapshot.locked);
  $("app").classList.toggle("hidden", snapshot.locked);
  if (snapshot.platform !== "windows") {
    document.querySelectorAll<HTMLOptionElement>("option[data-win-only]").forEach((o) => (o.disabled = true));
  }
  if (!selected()) selectedId = snapshot.accounts[0]?.id ?? null;
  renderFilters();
  render();
}

function renderFilters() {
  const buttons = FILTERS.filter((f) => f.id === "all" || snapshot.accounts.some((a) => a.default_game === f.id)).map((f) => {
    const b = el("button", "rail-btn");
    b.type = "button";
    b.setAttribute("aria-pressed", String(filter === f.id));
    b.append(el("span", "glyph", f.glyph), f.label);
    b.addEventListener("click", () => {
      filter = f.id;
      renderFilters();
      render();
    });
    return b;
  });
  $("filters").replaceChildren(...buttons);
}

function visibleAccounts() {
  const query = $<HTMLInputElement>("search").value.trim().toLowerCase();
  return snapshot.accounts.filter(
    (a) =>
      (filter === "all" || a.default_game === filter) &&
      `${a.label} ${a.username} ${a.default_game ? GAME_LABEL[a.default_game] : ""}`.toLowerCase().includes(query),
  );
}

function render() {
  const shown = visibleAccounts();
  const canReorder = shown.length === snapshot.accounts.length; // reordering a filtered list would scramble it
  const tiles = shown.map((acc) => {
    const li = el("li", "tile");
    li.tabIndex = 0;
    li.dataset.id = acc.id;
    li.draggable = canReorder;
    li.setAttribute("aria-selected", String(acc.id === selectedId));
    const art = el("div", "art");
    paintArt(art, acc);
    const info = el("div", "info");
    const rank = acc.default_game ? rankOf(acc, acc.default_game) : null;
    info.append(el("strong", "", acc.label), el("span", "", acc.default_game ? GAME_LABEL[acc.default_game] : acc.username));
    if (rank) info.append(el("span", "rank", rankText(rank)));
    li.append(art, info);
    const flags = el("div", "badges");
    if (isActive(acc)) flags.append(el("div", "badge", "Signed in"));
    if (banLines(acc).length) flags.append(el("div", "badge ban", "Banned"));
    const soonest = decayLines(acc).sort((a, b) => a.days - b.days)[0];
    if (soonest) flags.append(el("div", `badge decay${soonest.urgent ? " urgent" : ""}`, `Decay ${soonest.days}d`));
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
    addDrag(li);
    return li;
  });
  $("accounts").replaceChildren(...tiles);
  $("accounts").classList.toggle("hidden", tiles.length === 0);

  const none = snapshot.accounts.length === 0;
  $("empty").classList.toggle("hidden", tiles.length > 0);
  $("empty-title").textContent = none ? "Welcome" : "Nothing here";
  $("empty-text").textContent = none
    ? "Add each account once. After that, switching is one click, and your passwords stay on this computer."
    : "No account matches this filter.";
  $("empty-add").classList.toggle("hidden", !none);
  renderDetail();
}

function select(id: string) {
  selectedId = id;
  localStorage.setItem("selected", id);
  // Update in place so a double-click still lands on the same element.
  document.querySelectorAll<HTMLElement>(".tile").forEach((t) => t.setAttribute("aria-selected", String(t.dataset.id === id)));
  renderDetail();
}

function renderDetail() {
  const acc = selected();
  $("detail").classList.toggle("hidden", !acc);
  $("detail-none").classList.toggle("hidden", !!acc);
  if (!acc) return;
  paintArt($("detail-art"), acc);
  $("detail-name").textContent = acc.label;
  $("detail-user").textContent = acc.username + (isActive(acc) ? " · signed in now" : "");
  $("detail-game").textContent = acc.default_game ? GAME_LABEL[acc.default_game] : "No main game";
  renderInsights(acc);
  const playsGame = !!acc.default_game && snapshot.settings.launch_game_after_login;
  $("play").textContent = playsGame ? "Play" : "Sign in";
  $("signin-only").classList.toggle("hidden", !playsGame);
  for (const id of ["play", "signin-only", "edit", "delete"]) $<HTMLButtonElement>(id).disabled = busy;
}

function renderInsights(acc: Account) {
  const alerts = [
    ...banLines(acc).map((t) => el("div", "alert ban", t)),
    ...decayLines(acc).map((d) => el("div", `alert decay${d.urgent ? " urgent" : ""}`, d.text)),
  ];
  const note = decayNote(acc);
  if (note) alerts.push(el("div", "alert", note));
  $("detail-alerts").replaceChildren(...alerts);

  // Valorant ranks need a HenrikDev key; the Settings field is hidden for now, so the row only
  // shows for accounts that already have a Valorant rank saved.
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
    !canLookUp(acc) ? "Sign in once, or add the Riot ID and region, to see ranks." : times.length ? `Ranks updated ${ago(Math.min(...times))}` : "Ranks not loaded yet",
    acc.info.checked_at ? `Bans checked ${ago(acc.info.checked_at)}` : "Bans are checked when you sign in",
  ];
  $("detail-updated").textContent = lines.join(" · ");
  const button = $<HTMLButtonElement>("refresh");
  button.disabled = !canLookUp(acc) || refreshing.has(acc.id);
  button.textContent = refreshing.has(acc.id) ? "Refreshing…" : "↻ Refresh ranks";
}

const refreshing = new Set<string>();

/** `quiet` refreshes run in the background and never interrupt with errors. */
async function refreshRanks(id: string, quiet = false) {
  if (refreshing.has(id)) return;
  refreshing.add(id);
  renderDetail();
  try {
    const { account, problems } = await api.refreshRanks(id);
    snapshot.accounts = snapshot.accounts.map((a) => (a.id === id ? account : a));
    if (!quiet && problems.length) banner(problems.join(" · "));
  } catch (e) {
    if (!quiet) banner(errorMessage(e));
  } finally {
    refreshing.delete(id);
    render();
  }
}

/** One account at a time, with a pause, to be gentle with the rank services. */
let sweeping = false;
async function refreshStaleRanks() {
  if (sweeping || snapshot.locked) return;
  sweeping = true;
  try {
    for (const { id } of snapshot.accounts.filter((a) => ranksAreStale(a))) {
      await refreshRanks(id, true);
      await new Promise((done) => setTimeout(done, 2500));
    }
  } finally {
    sweeping = false;
  }
}

function showProgress(step: string, message: string) {
  const at = STEP_INDEX[step] ?? 0;
  [...$("steps").children].forEach((li, i) => (li.className = i < at ? "done" : i === at ? "now" : ""));
  $("progress-text").textContent = message;
}

async function doSwitch(acc: Account, launch?: boolean) {
  if (busy) return;
  select(acc.id);
  banner(null);
  busy = true;
  renderDetail();
  paintArt($("progress-art"), acc);
  $("progress-title").textContent = `Switching to ${acc.label}`;
  showProgress("starting", "Connecting to Riot Client…");
  $("progress").classList.remove("hidden");
  $("cancel-switch").focus();
  try {
    await api.switchTo(acc.id, launch);
    banner(`You're signed in as ${acc.label}. Have a good game!`, "info");
  } catch (e) {
    banner(errorMessage(e));
  } finally {
    busy = false;
    $("progress").classList.add("hidden");
    showSession(await api.status());
  }
}

async function doDelete(acc: Account) {
  if (!confirm(`Delete "${acc.label}"? Its saved password is removed from secure storage.`)) return;
  try {
    await api.remove(acc.id);
    await refresh();
  } catch (e) {
    banner(errorMessage(e));
  }
}

const withSelected = (f: (a: Account) => void) => () => {
  const acc = selected();
  if (acc) f(acc);
};
$("play").addEventListener("click", withSelected((a) => void doSwitch(a)));
$("signin-only").addEventListener("click", withSelected((a) => void doSwitch(a, false)));
$("edit").addEventListener("click", withSelected((a) => openAccountDialog(a)));
$("delete").addEventListener("click", withSelected((a) => void doDelete(a)));
$("refresh").addEventListener("click", withSelected((a) => void refreshRanks(a.id)));
$("cancel-switch").addEventListener("click", () => void api.cancel());
$("search").addEventListener("input", render);
document.addEventListener("keydown", (e) => {
  if (!(e.metaKey || e.ctrlKey) || snapshot.locked || busy || document.querySelector("dialog[open]")) return;
  if (e.key === "f") {
    e.preventDefault();
    $("search").focus();
  } else if (e.key === "n") {
    e.preventDefault();
    openAccountDialog();
  }
});

// ---- drag to reorder ----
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
      await refresh();
    } catch (e) {
      banner(errorMessage(e));
    }
  });
}

// ---- account dialog ----
const accountDialog = $<HTMLDialogElement>("account-dialog");
const accountForm = $<HTMLFormElement>("account-form");

function openAccountDialog(acc?: Account) {
  editingId = acc?.id ?? null;
  accountForm.reset();
  $("account-title").textContent = acc ? "Edit account" : "Add account";
  $("password-hint").classList.toggle("hidden", !acc);
  const f = accountForm.elements as any;
  f.password.required = !acc;
  if (acc) {
    f.label.value = acc.label;
    f.username.value = acc.username;
    f.default_game.value = acc.default_game ?? "";
    f.color.value = accountColor(acc);
    f.riot_id.value = acc.riot_id ?? "";
    f.region.value = acc.region ?? "";
  }
  accountDialog.showModal();
}

accountForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const fd = new FormData(accountForm);
  const input: AccountInput = {
    label: String(fd.get("label")),
    username: String(fd.get("username")),
    password: String(fd.get("password")) || null,
    default_game: (String(fd.get("default_game")) || null) as Game | null,
    color: String(fd.get("color")),
    riot_id: String(fd.get("riot_id")) || null,
    region: String(fd.get("region")) || null,
  };
  try {
    const saved = editingId ? await api.update(editingId, input) : await api.add(input);
    accountForm.reset(); // don't keep the password in the DOM
    accountDialog.close();
    selectedId = saved.id;
    filter = "all";
    await refresh();
    if (canLookUp(saved)) void refreshRanks(saved.id);
  } catch (err) {
    accountDialog.close();
    banner(errorMessage(err));
  }
});
$("account-cancel").addEventListener("click", () => {
  accountForm.reset();
  accountDialog.close();
});
$("add").addEventListener("click", () => openAccountDialog());
$("empty-add").addEventListener("click", () => openAccountDialog());

// ---- settings ----
const settingsDialog = $<HTMLDialogElement>("settings-dialog");
const settingsForm = $<HTMLFormElement>("settings-form");
$("open-settings").addEventListener("click", () => {
  const f = settingsForm.elements as any;
  f.launch_game_after_login.checked = snapshot.settings.launch_game_after_login;
  f.show_on_logout.checked = snapshot.settings.show_on_logout;
  f.autostart.checked = snapshot.autostart;
  f.usage_stats.checked = snapshot.settings.usage_stats;
  $("current-pin-row").classList.toggle("hidden", !snapshot.settings.has_pin);
  settingsDialog.showModal();
});
$("settings-cancel").addEventListener("click", () => settingsDialog.close());
settingsForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const f = settingsForm.elements as any;
  try {
    await api.saveSettings({
      launchGameAfterLogin: f.launch_game_after_login.checked,
      showOnLogout: f.show_on_logout.checked,
      autostart: f.autostart.checked,
      usageStats: f.usage_stats.checked,
    });
    settingsDialog.close();
    await refresh();
  } catch (err) {
    settingsDialog.close();
    banner(errorMessage(err));
  }
});
$("save-pin").addEventListener("click", async () => {
  const f = settingsForm.elements as any;
  try {
    await api.setPin(f.current_pin.value, f.new_pin.value || null);
    f.current_pin.value = f.new_pin.value = "";
    settingsDialog.close();
    banner("PIN updated.", "info");
    await refresh();
  } catch (err) {
    settingsDialog.close();
    banner(errorMessage(err));
  }
});


// ---- lock ----
$("unlock-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const input = $<HTMLInputElement>("unlock-pin");
  try {
    await api.unlock(input.value);
    input.value = "";
    banner(null);
    await refresh();
    void refreshStaleRanks();
  } catch (err) {
    banner(errorMessage(err));
  }
});

// ---- live Riot Client status ----
function showSession(s: SessionStatus) {
  session = s;
  const node = $("session");
  if (!s.client_running) node.textContent = "Riot Client is closed";
  else if (!s.signed_in) node.textContent = "Riot Client is signed out";
  else node.textContent = `Signed in as ${s.riot_id ?? s.username ?? "unknown"}`;
  node.dataset.state = s.signed_in ? "in" : s.client_running ? "out" : "off";
  if (snapshot) render();
}

// Outside the app (plain `npm run dev` in a browser) show sample data.
if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) (await import("./devmock")).install();

events.onSession(showSession);
events.onAccountsChanged(async () => {
  await refresh();
  void refreshStaleRanks();
});
events.onProgress((p) => showProgress(p.step, p.message));
events.onLoggedOut(() => banner("You signed out of the Riot Client. Who's playing next?", "info"));

// ---- Updates: update.json in the repo decides what is latest and what is still supported.
let updateDismissed = false;
let updating = false;

function showUpdate(info: UpdateInfo) {
  const required = info.available && info.mandatory;
  $("must-update").classList.toggle("hidden", !required);
  if (required) {
    $("must-update-text").textContent =
      info.message ?? `Version ${info.current} is no longer supported. Update to ${info.latest} to keep using SwitchDeck.`;
  }
  const optional = info.available && !info.mandatory && !updateDismissed;
  $("update-bar").classList.toggle("hidden", !optional);
  if (optional) {
    $("update-text").textContent = `SwitchDeck ${info.latest} is available.` + (info.message ? ` ${info.message}` : "");
  }
}

async function checkForUpdate(manual = false) {
  try {
    const info = await api.checkUpdate();
    if (manual) updateDismissed = false;
    showUpdate(info);
    if (manual && !info.available) banner(`You're on the latest version (${info.current}).`, "info");
  } catch (err) {
    if (manual) banner(errorMessage(err)); // stay quiet when offline in the background
  }
}

async function installUpdate() {
  if (updating) return;
  updating = true;
  const buttons = [$<HTMLButtonElement>("update-now"), $<HTMLButtonElement>("must-update-btn"), $<HTMLButtonElement>("check-update")];
  buttons.forEach((b) => (b.disabled = true));
  const status = (t: string) => {
    $("must-update-status").textContent = t;
    $("update-text").textContent = t;
  };
  status("Downloading the update…");
  try {
    await api.installUpdate(); // restarts the app when it succeeds
  } catch (err) {
    status("");
    banner(errorMessage(err));
    void checkForUpdate();
  } finally {
    updating = false;
    buttons.forEach((b) => (b.disabled = false));
  }
}

events.onUpdateProgress(({ downloaded, total }) => {
  const pct = total ? ` ${Math.min(100, Math.round((downloaded / total) * 100))}%` : "";
  const t = `Downloading the update…${pct}`;
  $("must-update-status").textContent = t;
  $("update-text").textContent = t;
});
$("update-now").addEventListener("click", () => void installUpdate());
$("must-update-btn").addEventListener("click", () => void installUpdate());
$("update-later").addEventListener("click", () => {
  updateDismissed = true;
  $("update-bar").classList.add("hidden");
});
$("check-update").addEventListener("click", () => void checkForUpdate(true));
void getVersion().then((v) => ($("app-version").textContent = v));
void checkForUpdate();
setInterval(() => void checkForUpdate(), 4 * 60 * 60_000);

await refresh();
showSession(await api.status());
void refreshStaleRanks();
setInterval(() => void refreshStaleRanks(), 5 * 60_000);


// Windows draws no native frame (see lib.rs); wire up our own title bar buttons.
if (/windows/i.test(navigator.userAgent)) {
  document.body.classList.add("win");
  const win = getCurrentWindow();
  document.getElementById("win-min")?.addEventListener("click", () => void win.minimize());
  document.getElementById("win-max")?.addEventListener("click", () => void win.toggleMaximize());
  document.getElementById("win-close")?.addEventListener("click", () => void win.close());
}

// Show the shortcut that matches the OS: ⌘ on macOS, Ctrl elsewhere (the key handler accepts both).
{
  const mod = /Mac|iPhone|iPad/i.test(navigator.userAgent) ? "⌘" : "Ctrl+";
  const search = document.getElementById("search") as HTMLInputElement | null;
  if (search) search.placeholder = `Search  ${mod}F`;
}
