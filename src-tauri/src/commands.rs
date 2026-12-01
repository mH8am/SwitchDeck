use crate::error::{AppError, AppResult};
use crate::ranks;
use crate::riot::local_api::now_ms;
use crate::riot::login::{self, Progress, Reporter};
use crate::settings::PublicSettings;
use crate::state::AppState;
use crate::vault::{Account, AccountInput, Rank};
use crate::watcher::{self, SessionStatus};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;

fn require_unlocked(state: &AppState) -> AppResult<()> {
    if state.unlocked.load(Ordering::SeqCst) {
        Ok(())
    } else {
        Err(AppError::WrongPin)
    }
}

#[derive(Serialize)]
pub struct Snapshot {
    accounts: Vec<Account>,
    settings: PublicSettings,
    autostart: bool,
    locked: bool,
    platform: &'static str,
}

#[tauri::command]
pub fn get_state(app: AppHandle, state: State<'_, AppState>) -> Snapshot {
    let locked = !state.unlocked.load(Ordering::SeqCst);
    Snapshot {
        accounts: if locked { vec![] } else { state.vault.list() },
        settings: state.settings.lock().unwrap().public(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        locked,
        platform: std::env::consts::OS,
    }
}

#[tauri::command]
pub fn unlock(pin: String, state: State<'_, AppState>) -> AppResult<()> {
    if state.settings.lock().unwrap().verify_pin(&pin) {
        state.unlocked.store(true, Ordering::SeqCst);
        Ok(())
    } else {
        Err(AppError::WrongPin)
    }
}

#[tauri::command]
pub fn add_account(input: AccountInput, state: State<'_, AppState>) -> AppResult<Account> {
    require_unlocked(&state)?;
    state.vault.add(input)
}

#[tauri::command]
pub fn update_account(id: String, input: AccountInput, state: State<'_, AppState>) -> AppResult<Account> {
    require_unlocked(&state)?;
    state.vault.update(&id, input)
}

#[tauri::command]
pub fn delete_account(id: String, state: State<'_, AppState>) -> AppResult<()> {
    require_unlocked(&state)?;
    state.vault.remove(&id)
}

#[tauri::command]
pub fn reorder_accounts(ids: Vec<String>, state: State<'_, AppState>) -> AppResult<()> {
    require_unlocked(&state)?;
    state.vault.reorder(&ids)
}

struct EventReporter(AppHandle);
impl Reporter for EventReporter {
    fn report(&self, p: Progress) {
        let _ = self.0.emit("riot://progress", p);
    }
}

/// Resets the `switching` flag even if the flow errors or panics.
struct SwitchGuard<'a>(&'a AppState);
impl Drop for SwitchGuard<'_> {
    fn drop(&mut self) {
        self.0.switching.store(false, Ordering::SeqCst);
    }
}

#[tauri::command]
pub async fn switch_account(
    id: String,
    launch: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<()> {
    require_unlocked(&state)?;
    if state.outdated.load(Ordering::SeqCst) {
        return Err(AppError::Unknown("This version of SwitchDeck is no longer supported. Update it to keep switching accounts.".into()));
    }
    if state.switching.swap(true, Ordering::SeqCst) {
        return Err(AppError::Unknown("A switch is already in progress.".into()));
    }
    let _guard = SwitchGuard(&state);
    let account = state.vault.get(&id)?;
    let password = state.vault.password(&id)?;
    let launch_default = launch.unwrap_or_else(|| state.settings.lock().unwrap().launch_game_after_login);
    let game = if launch_default { account.default_game } else { None };
    let reporter = EventReporter(app);
    // Dropping the flow stops it at its next wait; typing itself is never cut mid-key.
    tokio::select! {
        result = login::switch_to(&account, &password, game, &reporter) => result,
        _ = state.cancel.notified() => Err(AppError::Cancelled),
    }
}

#[tauri::command]
pub fn cancel_switch(state: State<'_, AppState>) {
    // Wakes only a switch that is currently waiting; a later one is unaffected.
    state.cancel.notify_waiters();
}

#[tauri::command]
pub async fn riot_status() -> SessionStatus {
    watcher::current_status().await
}

#[derive(Serialize)]
pub struct RankReport {
    account: Account,
    problems: Vec<String>,
}

/// Looks up all three ranks. A failed lookup keeps the previous value.
#[tauri::command]
pub async fn refresh_ranks(id: String, state: State<'_, AppState>) -> AppResult<RankReport> {
    require_unlocked(&state)?;
    let account = state.vault.get(&id)?;
    let (Some((name, tag)), Some(region)) =
        (account.riot_id.as_deref().and_then(|r| r.rsplit_once('#')), account.region.as_deref())
    else {
        return Err(AppError::Unknown("Add this account's Riot ID (Name#TAG) and region first, or sign in once to fill them in.".into()));
    };
    if !ranks::REGIONS.contains(&region) {
        return Err(AppError::Unknown("Unknown region.".into()));
    }
    let key = if state.settings.lock().unwrap().has_valorant_key { state.vault.valorant_key().ok() } else { None };
    let now = now_ms();
    let valorant = async {
        match &key {
            Some(k) => Some(ranks::valorant(name, tag, region, k, now).await),
            None => None,
        }
    };
    let (lol, tft, val) = tokio::join!(ranks::lol(name, tag, region, now), ranks::tft(name, tag, region, now), valorant);

    let mut problems = Vec::new();
    state.vault.modify(&id, |a| {
        // The account may have been edited while we were waiting.
        if a.riot_id != account.riot_id || a.region != account.region {
            return false;
        }
        let mut put = |game: &str, slot: &mut Option<Rank>, result: Result<Rank, String>| match result {
            Ok(rank) => *slot = Some(rank),
            Err(why) => problems.push(format!("{game}: {why}")),
        };
        put("LoL", &mut a.info.lol, lol);
        put("TFT", &mut a.info.tft, tft);
        if let Some(val) = val {
            put("Valorant", &mut a.info.valorant, val);
        }
        true
    })?;
    Ok(RankReport { account: state.vault.get(&id)?, problems })
}

/// An empty key removes it.
#[tauri::command]
pub fn set_valorant_key(key: String, state: State<'_, AppState>) -> AppResult<()> {
    require_unlocked(&state)?;
    let key = key.trim();
    state.vault.set_valorant_key(key)?;
    let mut s = state.settings.lock().unwrap();
    s.has_valorant_key = !key.is_empty();
    s.save(&state.data_dir)
}

#[tauri::command]
pub fn update_settings(
    launch_game_after_login: bool,
    show_on_logout: bool,
    autostart: bool,
    usage_stats: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PublicSettings> {
    require_unlocked(&state)?;
    let mut s = state.settings.lock().unwrap();
    s.launch_game_after_login = launch_game_after_login;
    s.show_on_logout = show_on_logout;
    s.usage_stats = usage_stats;
    s.save(&state.data_dir)?;
    let al = app.autolaunch();
    let _ = if autostart { al.enable() } else { al.disable() };
    Ok(s.public())
}

#[tauri::command]
pub fn set_pin(current: String, new_pin: Option<String>, state: State<'_, AppState>) -> AppResult<()> {
    let mut s = state.settings.lock().unwrap();
    if !s.verify_pin(&current) {
        return Err(AppError::WrongPin);
    }
    s.set_pin(new_pin.as_deref())?;
    s.save(&state.data_dir)
}
