// Runs inside the Riot Client login page while we hold a debugging connection.
// Fills the form the way the page's own React handlers expect. It never reads
// tokens, never hooks client functions and never touches the captcha.
// Approach adapted from Tariolle/LeagueAccounts (MIT, see THIRD_PARTY_NOTICES.md).
(() => {
  const field = (name) => document.querySelector(`input[name="${name}"]`);
  const props = (el) => el && el[Object.keys(el).find((k) => k.startsWith("__reactProps$"))];
  const windowAction = (name) => window.riotInvoke?.({ request: JSON.stringify({ name, params: [] }) });
  const pause = (ms) => new Promise((done) => setTimeout(done, ms));

  globalThis.__switcher = {
    ready: () =>
      !!field("username") && !!field("password") &&
      document.querySelector('[data-testid="login-form"]')?.dataset.loggingIn === "false",

    async fill(username, password) {
      if (!this.ready()) return false;
      const values = [["username", username], ["password", password]];
      for (const [name, value] of values) {
        const input = field(name);
        if (input.disabled || typeof props(input)?.onChange !== "function") return false;
        input.value = value; // replaces whatever was there
        props(input).onChange({ target: input, currentTarget: input });
      }
      await pause(300);
      return values.every(([name, value]) => field(name)?.value === value && props(field(name))?.value === value);
    },

    submit() {
      const form = field("password")?.form;
      if (!form) return false;
      form.requestSubmit();
      return true;
    },

    // "captcha" | "rejected" | "waiting"
    status() {
      const overlay = document.querySelector('[aria-label="hcaptcha challenge"]');
      if (overlay && overlay.getBoundingClientRect().width > 0) {
        const style = getComputedStyle(overlay);
        if (style.visibility !== "hidden" && style.opacity !== "0") return "captcha";
      }
      if (document.querySelector('[data-testid="login-form-error-tooltip"]') && !field("password")?.value) return "rejected";
      return "waiting";
    },

    minimize: () => void windowAction("Window.Minimize"),
    show() {
      windowAction("Window.Restore");
      windowAction("Window.Show");
    },
  };
  return true;
})()
