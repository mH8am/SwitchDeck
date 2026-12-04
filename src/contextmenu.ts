// Right-click menus. Accounts get an action menu, empty space gets "Add account" and
// "Settings", text fields keep the normal copy/paste menu, and everywhere else the browser's
// own menu (Reload, Inspect, Back…) is switched off because it has no use in this app.
import type { Account, Game } from "./api";
import { $, el } from "./dom";
import { t } from "./i18n";
import { gameName } from "./accounts";
import { GAMES, playableOn } from "./games";
import { canLookUp } from "./insights";
import { store } from "./store";
import { toast } from "./toast";

export interface MenuActions {
  select(id: string): void;
  play(a: Account, launch?: Game | "none"): void;
  refresh(a: Account): void;
  edit(a: Account): void;
  remove(a: Account): void;
  addAccount(): void;
  openSettings(): void;
}

type Item = { label: string; run: () => void; disabled?: boolean; danger?: boolean; primary?: boolean } | "separator";

const menu = () => $("ctx-menu");
let returnFocus: HTMLElement | null = null;

export function closeMenu() {
  const m = menu();
  if (m.classList.contains("hidden")) return;
  m.classList.add("hidden");
  m.replaceChildren();
  returnFocus?.focus?.();
  returnFocus = null;
}

async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const box = document.createElement("textarea");
    box.value = text;
    box.style.cssText = "position:fixed;opacity:0";
    document.body.append(box);
    box.select();
    const ok = document.execCommand("copy");
    box.remove();
    if (!ok) return;
  }
  toast(t("ctx.copied"), "info");
}

function openMenu(items: Item[], x: number, y: number) {
  const m = menu();
  returnFocus = document.activeElement as HTMLElement | null;
  m.replaceChildren(
    ...items.map((item) => {
      if (item === "separator") return el("div", "ctx-sep");
      const b = el("button", `ctx-item${item.danger ? " danger" : ""}${item.primary ? " primary-item" : ""}`, item.label);
      b.type = "button";
      b.setAttribute("role", "menuitem");
      b.disabled = !!item.disabled;
      b.addEventListener("click", () => {
        closeMenu();
        item.run();
      });
      return b;
    }),
  );
  m.classList.remove("hidden");
  // Keep the whole menu inside the window.
  const { width, height } = m.getBoundingClientRect();
  m.style.left = `${Math.max(4, Math.min(x, window.innerWidth - width - 4))}px`;
  m.style.top = `${Math.max(4, Math.min(y, window.innerHeight - height - 4))}px`;
  m.querySelector<HTMLButtonElement>(".ctx-item:not(:disabled)")?.focus();
}

function accountItems(a: Account, act: MenuActions): Item[] {
  const busy = store.busy;
  const items: Item[] = GAMES.filter((g) => a.games.includes(g) && playableOn(g, store.snapshot.platform)).map((game) => ({
    label: game === a.default_game ? t("detail.play_main", { game: gameName(game) }) : t("detail.play_game", { game: gameName(game) }),
    run: () => act.play(a, game),
    disabled: busy,
    primary: game === a.default_game,
  }));
  items.push({ label: t("detail.sign_in_only"), run: () => act.play(a, "none"), disabled: busy });
  items.push("separator");
  if (canLookUp(a)) {
    items.push({ label: t("ctx.refresh_ranks"), run: () => act.refresh(a), disabled: store.refreshing.has(a.id) });
  }
  items.push({ label: t("ctx.copy_username"), run: () => void copy(a.username) });
  if (a.riot_id) items.push({ label: t("ctx.copy_riot_id"), run: () => void copy(a.riot_id!) });
  items.push(
    "separator",
    { label: t("detail.edit"), run: () => act.edit(a), disabled: busy },
    { label: t("detail.delete"), run: () => act.remove(a), disabled: busy, danger: true },
  );
  return items;
}

export function initContextMenu(act: MenuActions) {
  document.addEventListener("contextmenu", (e) => {
    const target = e.target as HTMLElement;
    // Fields where people paste or copy keep the normal menu.
    if (target.closest("input, textarea")) return;
    e.preventDefault();
    closeMenu();
    const locked = store.snapshot?.locked ?? true;
    if (locked || document.querySelector("dialog[open]") || !$("progress").classList.contains("hidden")) return;

    // From the keyboard (menu key or Shift+F10) there is no pointer position: use the element.
    const at = (el: HTMLElement) => {
      if (e.clientX || e.clientY) return { x: e.clientX, y: e.clientY };
      const r = el.getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    };

    const tile = target.closest<HTMLElement>(".tile");
    if (tile) {
      const acc = store.snapshot.accounts.find((a) => a.id === tile.dataset.id);
      if (!acc) return;
      act.select(acc.id);
      const { x, y } = at(tile);
      openMenu(accountItems(acc, act), x, y);
      return;
    }
    // Empty space in the account area.
    if (target.closest(".stage") && !target.closest(".topbar, .update-bar")) {
      const { x, y } = at(target);
      openMenu(
        [
          { label: t("account.add"), run: act.addAccount },
          { label: t("rail.settings"), run: act.openSettings },
        ],
        x,
        y,
      );
    }
  });

  // Close on anything else the user does.
  document.addEventListener("pointerdown", (e) => {
    if (!(e.target as HTMLElement).closest("#ctx-menu")) closeMenu();
  }, true);
  window.addEventListener("blur", closeMenu);
  window.addEventListener("resize", closeMenu);
  document.addEventListener("scroll", closeMenu, true);
  document.addEventListener("keydown", (e) => {
    const m = menu();
    if (m.classList.contains("hidden")) return;
    const items = [...m.querySelectorAll<HTMLButtonElement>(".ctx-item:not(:disabled)")];
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      closeMenu();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = e.key === "ArrowDown" ? (i + 1) % items.length : (i - 1 + items.length) % items.length;
      items[next]?.focus();
    }
  }, true);
}
