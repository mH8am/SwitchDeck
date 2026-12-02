// Update checks: update.json in the repo decides what is latest and what is still supported.
import { getVersion } from "@tauri-apps/api/app";
import { api, events, type UpdateInfo } from "./api";
import { $ } from "./dom";
import { errorText, t } from "./i18n";
import { toast } from "./toast";

let dismissed = false;
let installing = false;
let last: UpdateInfo | null = null;

/** Release notes as a plain list (they come from the GitHub release text). */
function showNotes(boxId: string, notes: string | null) {
  const box = $<HTMLDetailsElement>(boxId);
  box.classList.toggle("hidden", !notes);
  box.querySelector("pre")!.textContent = notes ?? "";
}

export function renderUpdate(info: UpdateInfo | null = last) {
  last = info;
  if (!info) return;
  const required = info.available && info.mandatory;
  $("must-update").classList.toggle("hidden", !required);
  if (required) {
    $("must-update-text").textContent =
      info.message ?? t("update.unsupported", { current: info.current, latest: info.latest });
    showNotes("must-update-notes", info.notes);
  }
  const optional = info.available && !info.mandatory && !dismissed;
  $("update-bar").classList.toggle("hidden", !optional);
  if (optional && !installing) {
    $("update-text").textContent = t("update.available", { version: info.latest }) + (info.message ? ` ${info.message}` : "");
    showNotes("update-notes", info.notes);
  }
}

async function check(manual = false) {
  try {
    const info = await api.checkUpdate();
    if (manual) dismissed = false;
    renderUpdate(info);
    if (manual && !info.available) toast(t("update.latest", { version: info.current }), "info");
  } catch (err) {
    if (manual) toast(errorText(err)); // stay quiet when offline in the background
  }
}

function setStatus(text: string) {
  $("must-update-status").textContent = text;
  if (text) $("update-text").textContent = text;
}

async function install() {
  if (installing) return;
  installing = true;
  const buttons = ["update-now", "must-update-btn", "check-update"].map((id) => $<HTMLButtonElement>(id));
  buttons.forEach((b) => (b.disabled = true));
  setStatus(t("update.downloading"));
  try {
    await api.installUpdate(); // restarts the app when it succeeds
  } catch (err) {
    setStatus("");
    toast(errorText(err));
    void check();
  } finally {
    installing = false;
    buttons.forEach((b) => (b.disabled = false));
  }
}

export function initUpdates() {
  events.onUpdateProgress(({ downloaded, total }) => {
    const pct = total ? ` ${Math.min(100, Math.round((downloaded / total) * 100))}%` : "";
    setStatus(`${t("update.downloading")}${pct}`);
  });
  $("update-now").addEventListener("click", () => void install());
  $("must-update-btn").addEventListener("click", () => void install());
  $("update-later").addEventListener("click", () => {
    dismissed = true;
    $("update-bar").classList.add("hidden");
  });
  $("check-update").addEventListener("click", () => void check(true));
  void getVersion().then((v) => {
    const node = $("app-version");
    node.dataset.version = v;
    node.textContent = t("settings.version", { version: v });
  });
  void check();
  setInterval(() => void check(), 4 * 60 * 60_000);
}
