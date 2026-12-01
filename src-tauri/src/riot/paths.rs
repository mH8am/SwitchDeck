//! Where the Riot Client lives on each OS.
//! Verified on macOS: /Users/Shared/Riot Games/RiotClientInstalls.json → keys rc_default / rc_live.

use std::path::PathBuf;

pub fn installs_json() -> PathBuf {
    #[cfg(windows)]
    {
        let base = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        base.join("Riot Games").join("RiotClientInstalls.json")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/Users/Shared/Riot Games/RiotClientInstalls.json")
    }
}

/// `%LOCALAPPDATA%\Riot Games\Riot Client` or `~/Library/Application Support/Riot Games/Riot Client`.
pub fn client_data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = dirs::data_local_dir();
    #[cfg(not(windows))]
    let base = dirs::data_dir(); // ~/Library/Application Support
    base.map(|b| b.join("Riot Games").join("Riot Client"))
}

pub fn lockfile() -> Option<PathBuf> {
    client_data_dir().map(|d| d.join("Config").join("lockfile"))
}

/// Path to the RiotClientServices executable.
pub fn client_services() -> Option<PathBuf> {
    if let Some(p) = std::fs::read_to_string(installs_json()).ok().and_then(|s| parse_installs(&s)) {
        if p.exists() {
            return Some(p);
        }
    }
    fallback_paths().into_iter().find(|p| p.exists())
}

/// Folder every genuine Riot Client process runs from: the `.app` bundle on
/// macOS, the folder holding RiotClientServices.exe on Windows.
pub fn install_root(services: &std::path::Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        services.parent().map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        services.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from)
    }
}

/// The Riot Client's window program, started by the service.
pub fn window_exe(root: &std::path::Path) -> PathBuf {
    #[cfg(windows)]
    {
        root.join("RiotClientElectron").join("Riot Client.exe")
    }
    #[cfg(not(windows))]
    {
        root.join("Contents/Frameworks/Riot Client.app/Contents/MacOS/Riot Client")
    }
}

pub fn window_log_dir() -> PathBuf {
    #[cfg(windows)]
    {
        client_data_dir().unwrap_or_default().join("Logs").join("Riot Client UX Logs")
    }
    #[cfg(not(windows))]
    {
        dirs::home_dir().unwrap_or_default().join("Library/Logs/Riot Games/Riot Client")
    }
}

#[cfg(windows)]
pub const CRASHPAD_ENV: &str = "prod";
#[cfg(not(windows))]
pub const CRASHPAD_ENV: &str = "KeystoneFoundationLiveMac";

/// Where a running League client writes its lockfile.
pub fn league_lockfiles() -> Vec<PathBuf> {
    let json = std::fs::read_to_string(installs_json()).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let mut out: Vec<PathBuf> = v["associated_client"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(client, _)| league_lockfile_for(client))
        .collect();
    #[cfg(windows)]
    out.push(PathBuf::from(r"C:\Riot Games\League of Legends\lockfile"));
    #[cfg(not(windows))]
    out.push(PathBuf::from("/Applications/League of Legends.app/Contents/LoL/lockfile"));
    out
}

fn league_lockfile_for(client: &str) -> PathBuf {
    let path = PathBuf::from(client);
    // macOS lists the inner LeagueClient.app; Windows lists the install folder.
    if path.extension().is_some_and(|e| e == "app") {
        path.parent().unwrap_or(&path).join("lockfile")
    } else {
        path.join("lockfile")
    }
}

pub fn parse_installs(json: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    ["rc_default", "rc_live", "rc_beta"]
        .iter()
        .find_map(|k| v.get(k).and_then(|p| p.as_str()))
        .map(PathBuf::from)
}

fn fallback_paths() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        vec![PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe")]
    }
    #[cfg(not(windows))]
    {
        vec![
            PathBuf::from("/Users/Shared/Riot Games/Riot Client.app/Contents/MacOS/RiotClientServices"),
            PathBuf::from("/Applications/Riot Client.app/Contents/MacOS/RiotClientServices"),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn finds_bundle_root() {
        let s = std::path::Path::new("/Users/Shared/Riot Games/Riot Client.app/Contents/MacOS/RiotClientServices");
        assert_eq!(install_root(s).unwrap(), PathBuf::from("/Users/Shared/Riot Games/Riot Client.app"));
        assert!(install_root(std::path::Path::new("/usr/bin/x")).is_none());
    }

    #[test]
    fn parses_real_mac_installs_file() {
        let json = r#"{
            "associated_client": {},
            "patchlines": { "KeystoneFoundationLiveMac": "/x/RiotClientServices" },
            "rc_default": "/Users/Shared/Riot Games/Riot Client.app/Contents/MacOS/RiotClientServices",
            "rc_live": "/other"
        }"#;
        assert_eq!(
            parse_installs(json).unwrap(),
            PathBuf::from("/Users/Shared/Riot Games/Riot Client.app/Contents/MacOS/RiotClientServices")
        );
        assert_eq!(parse_installs(r#"{"rc_live":"C:\\Riot\\RCS.exe"}"#).unwrap(), PathBuf::from("C:\\Riot\\RCS.exe"));
        assert!(parse_installs("{}").is_none());
        assert!(parse_installs("not json").is_none());
    }
}
