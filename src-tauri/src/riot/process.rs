//! Start, stop and inspect Riot processes. Never touches game memory.

use crate::error::{AppError, AppResult};
use std::process::Command;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Game processes; switching while one runs is refused.
const GAME_PROCS: &[&str] = &[
    "valorant",
    "valorant-win64-shipping",
    "leagueclient",
    "leagueclientux",
    "league of legends",
    "lor",
];

fn normalized(name: &std::ffi::OsStr) -> String {
    let n = name.to_string_lossy().to_lowercase();
    n.strip_suffix(".exe").map(str::to_string).unwrap_or(n)
}

fn snapshot() -> System {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::new().with_exe(UpdateKind::Always).with_cmd(UpdateKind::Always),
    );
    sys
}

pub fn game_running() -> bool {
    snapshot().processes().values().any(|p| GAME_PROCS.contains(&normalized(p.name()).as_str()))
}

/// Whether `exe` lives inside the Riot Client install folder (games do not).
fn is_client_exe(exe: &std::path::Path, root: &std::path::Path) -> bool {
    let lower = |p: &std::path::Path| std::path::PathBuf::from(p.to_string_lossy().replace('\\', "/").to_lowercase());
    lower(exe).starts_with(lower(root))
}

/// Kills client processes matching `keep_if`; returns how many matched.
fn kill_matching(keep_if: impl Fn(&sysinfo::Process) -> bool, kill: bool) -> usize {
    let Some(root) = super::paths::client_services().and_then(|s| super::paths::install_root(&s)) else {
        return 0;
    };
    snapshot()
        .processes()
        .values()
        .filter(|p| p.exe().is_some_and(|e| is_client_exe(e, &root)) && keep_if(p))
        .inspect(|p| {
            if kill {
                p.kill();
            }
        })
        .count()
}

fn has_debug_flag(p: &sysinfo::Process) -> bool {
    p.cmd().iter().any(|a| a.to_string_lossy().starts_with(super::renderer::DEBUG_FLAG))
}

pub fn kill_client() {
    kill_matching(|_| true, true);
}

/// Never leave a debuggable login window behind (e.g. after a crash or Quit).
pub fn kill_debug_windows() {
    kill_matching(has_debug_flag, true);
}

#[cfg(test)]
pub fn debug_window_running() -> bool {
    kill_matching(has_debug_flag, false) > 0
}

/// Whether the client's window program is open (it is not when running headless).
pub fn window_running() -> bool {
    snapshot().processes().values().any(|p| normalized(p.name()) == "riot client")
}

/// Closes the whole client and waits for it to be gone.
pub async fn stop_client() -> AppResult<()> {
    for _ in 0..30 {
        if kill_matching(|_| true, true) == 0 {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    Err(AppError::Unknown("Could not close the Riot Client. Close it yourself (it may be running as administrator).".into()))
}

/// Service options a restart must preserve (chat proxies such as Deceive).
pub fn kept_service_args() -> Vec<String> {
    let mut kept: Vec<String> = snapshot()
        .processes()
        .values()
        .filter(|p| normalized(p.name()) == "riotclientservices")
        .flat_map(|p| p.cmd().iter().map(|a| a.to_string_lossy().into_owned()))
        .filter(|a| a.starts_with("--client-config-url="))
        .collect();
    kept.dedup();
    kept
}

fn client_cmd() -> AppResult<Command> {
    let exe = super::paths::client_services().ok_or(AppError::ClientNotInstalled)?;
    Ok(Command::new(exe))
}

/// Opens the Riot Client launcher window.
pub fn start_client() -> AppResult<()> {
    client_cmd()?.spawn().map_err(|e| AppError::Unknown(format!("Could not start Riot Client: {e}")))?;
    Ok(())
}
