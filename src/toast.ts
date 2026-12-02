// The message bar at the bottom. Fades away on its own; hovering keeps it.
import { $ } from "./dom";

let timer: number | undefined;
const SHOW_MS = { info: 4000, error: 9000 };
const FADE_MS = 400;

export function toast(text: string | null, kind: "error" | "info" = "error") {
  const box = $("banner");
  clearTimeout(timer);
  box.className = `toast ${kind}` + (text ? "" : " hidden");
  $("banner-text").textContent = text ?? "";
  if (text) scheduleFade(kind);
}

function scheduleFade(kind: "error" | "info", delay = SHOW_MS[kind]) {
  const box = $("banner");
  timer = window.setTimeout(() => {
    if (box.matches(":hover")) return scheduleFade(kind, 2000);
    box.classList.add("leaving");
    timer = window.setTimeout(() => toast(null), FADE_MS);
  }, delay);
}

export function initToast() {
  $("banner-close").addEventListener("click", () => toast(null));
}
