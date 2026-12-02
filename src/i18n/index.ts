// Tiny translation layer: `t(key, vars)` for code, `data-i18n*` attributes for the HTML.
import { en, type Key } from "./en";
import { fr } from "./fr";
import { es } from "./es";
import { ptBR } from "./pt-BR";
import { tr } from "./tr";
import { ko } from "./ko";

export type { Key };
export type Lang = "en" | "fr" | "es" | "pt-BR" | "tr" | "ko";
export type Dict = Record<Key, string>;

export const LANGUAGES: { id: Lang; name: string }[] = [
  { id: "en", name: "English" },
  { id: "fr", name: "Français" },
  { id: "es", name: "Español" },
  { id: "pt-BR", name: "Português (Brasil)" },
  { id: "tr", name: "Türkçe" },
  { id: "ko", name: "한국어" },
];

const DICTS: Record<Lang, Dict> = { en, fr, es, "pt-BR": ptBR, tr, ko };
const STORE_KEY = "lang";

/** "system" or a language id. */
export function chosenLanguage(): Lang | "system" {
  const saved = localStorage.getItem(STORE_KEY);
  return saved && saved in DICTS ? (saved as Lang) : "system";
}

function systemLanguage(): Lang {
  for (const tag of navigator.languages ?? [navigator.language]) {
    const lower = tag.toLowerCase();
    if (lower.startsWith("pt")) return "pt-BR";
    const base = lower.split("-")[0];
    const hit = LANGUAGES.find((l) => l.id === base);
    if (hit) return hit.id;
  }
  return "en";
}

let current: Lang = "en";

export function setLanguage(choice: Lang | "system") {
  if (choice === "system") localStorage.removeItem(STORE_KEY);
  else localStorage.setItem(STORE_KEY, choice);
  current = choice === "system" ? systemLanguage() : choice;
  document.documentElement.lang = current;
  applyStatic();
}

export const language = () => current;

export function t(key: Key, vars: Record<string, string | number> = {}): string {
  const text = DICTS[current][key] ?? en[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (m, name) => (name in vars ? String(vars[name]) : m));
}

/** Fills every element marked with data-i18n (text), -placeholder, -title or -aria. */
export function applyStatic(root: ParentNode = document) {
  root.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n as Key)));
  root.querySelectorAll<HTMLElement>("[data-i18n-placeholder]").forEach((el) =>
    el.setAttribute("placeholder", t(el.dataset.i18nPlaceholder as Key)),
  );
  root.querySelectorAll<HTMLElement>("[data-i18n-title]").forEach((el) => (el.title = t(el.dataset.i18nTitle as Key)));
  root.querySelectorAll<HTMLElement>("[data-i18n-aria]").forEach((el) =>
    el.setAttribute("aria-label", t(el.dataset.i18nAria as Key)),
  );
}

/** A backend error in the user's language. Unknown kinds keep the backend's English text. */
export function errorText(e: unknown): string {
  if (e && typeof e === "object" && "kind" in e) {
    const err = e as { kind: string; message: string; detail?: string | null };
    const key = `err.${err.kind}` as Key;
    if (key in en) return t(key, { detail: err.detail ?? "" });
    return err.message;
  }
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}
