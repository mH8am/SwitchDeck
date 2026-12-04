//! The tray icon. Its menu lists the saved accounts so you can switch without opening the window.

use crate::state::AppState;
use crate::{commands, riot, watcher};
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_notification::NotificationExt;

const TRAY_ID: &str = "tray";

/// Menu and notification wording, sent by the window in the user's language.
#[derive(Clone, serde::Deserialize)]
pub struct TrayText {
    show: String,
    quit: String,
    /// "{name}" is replaced by the account name.
    switch_to: String,
    locked: String,
    no_accounts: String,
    signed_in_as: String,
}

static TEXT: std::sync::Mutex<Option<TrayText>> = std::sync::Mutex::new(None);

fn text() -> TrayText {
    TEXT.lock().unwrap().clone().unwrap_or_else(|| TrayText {
        show: "Show SwitchDeck".into(),
        quit: "Quit".into(),
        switch_to: "Switch to {name}".into(),
        locked: "Unlock SwitchDeck to switch".into(),
        no_accounts: "No accounts yet".into(),
        signed_in_as: "Signed in as {name}.".into(),
    })
}

#[tauri::command]
pub fn set_tray_text(text: TrayText, app: AppHandle) {
    *TEXT.lock().unwrap() = Some(text);
    refresh(&app);
}
const ACCOUNT_PREFIX: &str = "acc:";

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let t = text();
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "show", &t.show, true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let state = app.state::<AppState>();
    if !state.unlocked.load(Ordering::SeqCst) {
        menu.append(&MenuItem::with_id(app, "locked", &t.locked, false, None::<&str>)?)?;
    } else {
        let accounts = state.vault.list();
        if accounts.is_empty() {
            menu.append(&MenuItem::with_id(app, "none", &t.no_accounts, false, None::<&str>)?)?;
        }
        let current = watcher::last_username();
        for a in accounts {
            let signed_in = current.as_deref().is_some_and(|u| u.eq_ignore_ascii_case(&a.username));
            let label = if signed_in { format!("✓ {}", a.label) } else { t.switch_to.replace("{name}", &a.label) };
            menu.append(&MenuItem::with_id(app, format!("{ACCOUNT_PREFIX}{}", a.id), label, true, None::<&str>)?)?;
        }
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", &t.quit, true, None::<&str>)?)?;
    Ok(menu)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("SwitchDeck")
        .menu(&build_menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| {
            let id = e.id.as_ref();
            match id {
                "show" => watcher::show_main(app),
                "quit" => {
                    riot::process::kill_debug_windows();
                    app.exit(0)
                }
                _ => {
                    if let Some(account_id) = id.strip_prefix(ACCOUNT_PREFIX) {
                        switch_from_tray(app.clone(), account_id.to_string());
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                watcher::show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Rebuilds the account list (after accounts change, lock/unlock, or a sign-in).
pub fn refresh(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn switch_from_tray(app: AppHandle, id: String) {
    tauri::async_runtime::spawn(async move {
        let label = app.state::<AppState>().vault.get(&id).map(|a| a.label).unwrap_or_default();
        let result = commands::run_switch(&app, &id, commands::Launch::Default).await;
        let body = match &result {
            Ok(()) => text().signed_in_as.replace("{name}", &label),
            Err(e) => e.to_string(),
        };
        let _ = app.notification().builder().title("SwitchDeck").body(body).show();
    });
}
