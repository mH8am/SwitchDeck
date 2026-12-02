//! Anonymous usage stats (Aptabase). Nothing here carries account data: only event names,
//! error kinds and crash locations. Everything is off when the user turns stats off.

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;
use tauri_plugin_aptabase::EventTracker;

/// Aptabase app key. It is public by design (it ships inside every copy of the app), not a secret.
/// A build can override it with the APTABASE_APP_KEY environment variable; an empty value turns tracking off.
pub const APP_KEY: &str = match option_env!("APTABASE_APP_KEY") {
    Some(k) => k,
    None => "A-EU-3498563911",
};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    // SWITCHDECK_NO_STATS=1 keeps test runs out of the numbers without touching the setting.
    let opted_out_by_env = std::env::var("SWITCHDECK_NO_STATS").is_ok_and(|v| v == "1");
    ENABLED.store(on && !APP_KEY.is_empty() && !opted_out_by_env, Ordering::SeqCst);
}

/// What the app should report about this start: a first install, an update (with the
/// old and new version numbers), or nothing special. Plain starts are `app_started`.
pub fn lifecycle_event(install_reported: bool, last_version: Option<&str>, current: &str) -> Option<(&'static str, Option<Value>)> {
    if !install_reported {
        return Some(("install", None));
    }
    match last_version {
        Some(v) if v == current => None,
        // Installed before versions were remembered (0.1.4 or older).
        None => Some(("app_updated", Some(json!({ "from": "unknown", "to": current })))),
        Some(v) => Some(("app_updated", Some(json!({ "from": v, "to": current })))),
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

pub fn track(app: &AppHandle, name: &str, props: Option<Value>) {
    if enabled() {
        let _ = app.track_event(name, props);
    }
}

/// Reports a crash (where it happened and the panic message, cut short), only when stats are on.
pub fn panic_hook() -> tauri_plugin_aptabase::PanicHook {
    Box::new(|client, info, message| {
        if !enabled() {
            return;
        }
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let message: String = message.chars().take(200).collect();
        let _ = client.track_event("app_crashed", Some(json!({ "location": location, "message": message })));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_start_is_an_install() {
        assert_eq!(lifecycle_event(false, None, "0.1.5"), Some(("install", None)));
    }

    #[test]
    fn same_version_is_a_plain_start() {
        assert_eq!(lifecycle_event(true, Some("0.1.5"), "0.1.5"), None);
    }

    #[test]
    fn a_new_version_is_an_update_with_both_numbers() {
        assert_eq!(
            lifecycle_event(true, Some("0.1.4"), "0.1.5"),
            Some(("app_updated", Some(json!({ "from": "0.1.4", "to": "0.1.5" }))))
        );
    }

    #[test]
    fn an_old_install_without_a_remembered_version_is_an_update_from_unknown() {
        assert_eq!(
            lifecycle_event(true, None, "0.1.5"),
            Some(("app_updated", Some(json!({ "from": "unknown", "to": "0.1.5" }))))
        );
    }
}
