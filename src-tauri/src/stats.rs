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
    ENABLED.store(on && !APP_KEY.is_empty(), Ordering::SeqCst);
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
