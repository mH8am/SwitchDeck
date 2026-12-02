// Small DOM helpers shared by every module.
export const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

export function el<K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text = "") {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = text;
  return node;
}

export const isMac = /Mac|iPhone|iPad/i.test(navigator.userAgent);
export const isWindows = /windows/i.test(navigator.userAgent);
