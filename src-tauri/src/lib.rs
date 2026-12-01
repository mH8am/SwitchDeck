mod commands;
mod error;
mod insights;
mod ranks;
mod riot;
mod settings;
mod state;
mod update;
mod vault;
mod watcher;

use state::AppState;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};
use tauri_plugin_aptabase::EventTracker;

/// Aptabase app key. It is public by design (it ships inside every copy of the app), not a secret.
/// A build can override it with the APTABASE_APP_KEY environment variable; an empty value turns tracking off.
const APTABASE_APP_KEY: &str = match option_env!("APTABASE_APP_KEY") {
    Some(k) => k,
    None => "A-EU-3498563911",
};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| watcher::show_main(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_aptabase::Builder::new(APTABASE_APP_KEY).build())
        .setup(|app| {
            riot::process::kill_debug_windows(); // left over from a crash
            let data_dir = app.path().app_data_dir()?;
            if let Some(old_dir) = data_dir.parent().map(|p| p.join("dev.riotswitcher.app")) {
                // A failure here must not stop the app; the old data stays where it is.
                let _ = vault::migrate_legacy(&data_dir, &old_dir, &vault::OsKeyring::legacy(), &vault::OsKeyring::current());
            }
            let vault = vault::Vault::open(&data_dir, Box::new(vault::OsKeyring::current()))?;
            let mut settings = settings::Settings::load(&data_dir);
            // Anonymous usage stats: never blocks startup, never sends account data.
            if settings.usage_stats && !APTABASE_APP_KEY.is_empty() {
                if !settings.install_reported && app.track_event("install", None).is_ok() {
                    settings.install_reported = true;
                    let _ = settings.save(&data_dir);
                }
                let _ = app.track_event("app_started", None);
            }
            let unlocked = settings.pin_hash.is_none();
            app.manage(AppState {
                vault,
                settings: Mutex::new(settings),
                data_dir,
                switching: AtomicBool::new(false),
                cancel: Default::default(),
                unlocked: AtomicBool::new(unlocked),
                outdated: AtomicBool::new(false),
            });

            let show = MenuItem::with_id(app, "show", "Show SwitchDeck", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("SwitchDeck")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "show" => watcher::show_main(app),
                    "quit" => {
                        riot::process::kill_debug_windows();
                        app.exit(0)
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        watcher::show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            // Windows: drop the native frame; the web UI draws its own title bar.
            #[cfg(target_os = "windows")]
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_decorations(false);
            }

            if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            watcher::spawn(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app in the tray so logout detection keeps working.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::unlock,
            commands::add_account,
            commands::update_account,
            commands::delete_account,
            commands::reorder_accounts,
            commands::switch_account,
            commands::cancel_switch,
            commands::refresh_ranks,
            commands::set_valorant_key,
            commands::riot_status,
            commands::update_settings,
            commands::set_pin,
            update::check_update,
            update::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SwitchDeck");
}
