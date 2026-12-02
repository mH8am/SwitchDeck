// Window chrome and keyboard shortcuts that differ between macOS and Windows.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { $, isMac, isWindows } from "./dom";
import { t } from "./i18n";

/** ⌘ on macOS, Ctrl+ elsewhere (the shortcut handler accepts both). */
export const shortcutPrefix = isMac ? "⌘" : "Ctrl+";

export function renderPlatformText() {
  $<HTMLInputElement>("search").placeholder = t("top.search", { shortcut: shortcutPrefix });
}

export function initPlatform() {
  // Windows draws no native frame (see lib.rs): wire up our own title bar buttons.
  if (isWindows) {
    document.body.classList.add("win");
    const win = getCurrentWindow();
    $("win-min").addEventListener("click", () => void win.minimize());
    $("win-max").addEventListener("click", () => void win.toggleMaximize());
    $("win-close").addEventListener("click", () => void win.close());
  }
}
