use crate::settings::Settings;
use crate::vault::Vault;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

pub struct AppState {
    pub vault: Vault,
    pub settings: Mutex<Settings>,
    pub data_dir: PathBuf,
    /// True while we drive a switch, so the watcher doesn't treat our own sign-out as the user's.
    pub switching: AtomicBool,
    /// Woken by the Cancel button.
    pub cancel: tokio::sync::Notify,
    /// False until the PIN is entered (true when no PIN is set).
    pub unlocked: AtomicBool,
    /// This version is below the minimum supported one; switching is refused until it updates.
    pub outdated: AtomicBool,
    /// Set after the computer's login confirmed the owner ("Forgot PIN?"): the next
    /// PIN change doesn't need the old PIN.
    pub pin_reset_allowed: AtomicBool,
}
