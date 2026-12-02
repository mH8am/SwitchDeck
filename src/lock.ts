// The PIN screen: unlocking, the wait after too many wrong PINs, "Forgot PIN?" via the
// computer's own login, and locking again after the user has been away.
import { api } from "./api";
import { $ } from "./dom";
import { errorText, t } from "./i18n";
import { store } from "./store";
import { toast } from "./toast";

let countdown: number | undefined;

/** Disables the PIN field and counts down while the backend refuses new tries. */
function waitFor(secs: number) {
  const input = $<HTMLInputElement>("unlock-pin");
  const button = $<HTMLButtonElement>("unlock-btn");
  const note = $("unlock-wait");
  clearInterval(countdown);
  let left = secs;
  const tick = () => {
    if (left <= 0) {
      clearInterval(countdown);
      input.disabled = button.disabled = false;
      note.textContent = "";
      input.focus();
      return;
    }
    input.disabled = button.disabled = true;
    note.textContent = t("lock.wait", { secs: left });
    left -= 1;
  };
  tick();
  countdown = window.setInterval(tick, 1000);
}

// ---- Auto-lock after being away ----
let lastActive = Date.now();
const markActive = () => (lastActive = Date.now());

async function lockIfIdle(reload: () => Promise<void>) {
  const s = store.snapshot;
  if (!s || s.locked || !s.settings.has_pin || store.busy) return;
  const minutes = s.settings.auto_lock_minutes;
  if (minutes > 0 && Date.now() - lastActive > minutes * 60_000) {
    document.querySelectorAll<HTMLDialogElement>("dialog[open]").forEach((d) => d.close());
    await api.lock();
    await reload();
  }
}

export function initLock(reload: () => Promise<void>, afterUnlock: () => void) {
  $("unlock-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const input = $<HTMLInputElement>("unlock-pin");
    try {
      await api.unlock(input.value);
      input.value = "";
      toast(null);
      markActive();
      await reload();
      afterUnlock();
    } catch (err) {
      input.value = "";
      const e = err as { kind?: string; detail?: string };
      if (e.kind === "PinLocked") waitFor(Number(e.detail) || 30);
      else toast(errorText(err));
    }
  });

  $("forgot-pin").addEventListener("click", async () => {
    try {
      await api.unlockWithOs();
      markActive();
      await reload();
      afterUnlock();
      $<HTMLFormElement>("newpin-form").reset();
      $<HTMLDialogElement>("newpin-dialog").showModal();
    } catch (err) {
      toast(errorText(err));
    }
  });

  $("newpin-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const pin = String(((e.target as HTMLFormElement).elements as any).pin.value);
    try {
      await api.setPin("", pin || null);
      $<HTMLDialogElement>("newpin-dialog").close();
      toast(t("settings.pin_updated"), "info");
      await reload();
    } catch (err) {
      toast(errorText(err));
    }
  });

  for (const ev of ["mousemove", "mousedown", "keydown", "wheel", "focus"]) window.addEventListener(ev, markActive, { passive: true });
  setInterval(() => void lockIfIdle(reload), 20_000);
}
