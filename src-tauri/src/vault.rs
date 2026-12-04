//! Account storage. Passwords live only in the OS secure store (macOS Keychain /
//! Windows Credential Manager). `accounts.json` holds non-secret metadata.

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zeroize::Zeroizing;

const KEYRING_SERVICE: &str = "dev.switchdeck.app";
const VALORANT_KEY_ID: &str = "valorant-api-key";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    Valorant,
    LeagueOfLegends,
    Tft,
    Runeterra,
}

impl Game {
    /// Every game, in the order the interface shows them.
    pub const ALL: [Game; 4] = [Game::Valorant, Game::LeagueOfLegends, Game::Tft, Game::Runeterra];

    /// Product id understood by `RiotClientServices --launch-product=`.
    pub fn product_id(self) -> &'static str {
        match self {
            Game::Valorant => "valorant",
            Game::LeagueOfLegends => "league_of_legends",
            Game::Tft => "teamfighttactics",
            Game::Runeterra => "bacon",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: String,
    pub label: String,
    pub username: String,
    pub default_game: Option<Game>,
    /// The games this account plays: only these get a button. Older saves have none and are
    /// filled in by `normalize_games` (the main game, or all of them).
    #[serde(default)]
    pub games: Vec<Game>,
    #[serde(default)]
    pub color: Option<String>,
    /// `Name#TAG`, used to look up ranks.
    #[serde(default)]
    pub riot_id: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    /// Free text from the user ("smurf, ranked only").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default)]
    pub info: AccountInfo,
}

/// Cached facts shown on the account. Nothing here is secret.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AccountInfo {
    pub lol: Option<Rank>,
    pub tft: Option<Rank>,
    pub valorant: Option<Rank>,
    pub bans: Vec<Ban>,
    pub decay: Option<Decay>,
    /// When bans were last read from the Riot Client.
    pub checked_at: Option<u64>,
    /// Last successful switch to this account (ms since epoch).
    pub last_played: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rank {
    pub name: String,
    pub points: Option<String>,
    pub wins: Option<u64>,
    pub losses: Option<u64>,
    pub fetched_at: u64,
}

/// A game suspension. `until_ms: None` means permanent.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Ban {
    pub scope: String,
    pub until_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Decay {
    pub solo_days: Option<u32>,
    pub flex_days: Option<u32>,
    pub read_at: u64,
}

/// One account inside an encrypted backup file.
#[derive(Serialize, Deserialize)]
pub struct BackupEntry {
    pub account: Account,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccountInput {
    pub label: String,
    pub username: String,
    /// `None` on update = keep the stored password.
    pub password: Option<String>,
    pub default_game: Option<Game>,
    #[serde(default)]
    pub games: Vec<Game>,
    pub color: Option<String>,
    #[serde(default)]
    pub riot_id: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// The account's games without repeats, in the interface's order. The main game is always one of
/// them. An empty list becomes the main game, or every game when there is none (old saves).
pub fn normalize_games(games: &[Game], main: Option<Game>) -> Vec<Game> {
    let wanted = |g: &Game| games.contains(g) || main == Some(*g);
    let list: Vec<Game> = Game::ALL.into_iter().filter(wanted).collect();
    if list.is_empty() {
        Game::ALL.to_vec()
    } else {
        list
    }
}

fn clean(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Abstraction over the secret store so tests don't touch the real keychain.
pub trait SecretStore: Send + Sync {
    fn set(&self, id: &str, secret: &str) -> AppResult<()>;
    fn get(&self, id: &str) -> AppResult<Zeroizing<String>>;
    fn delete(&self, id: &str) -> AppResult<()>;
}

/// The OS secure store, under a service name.
pub struct OsKeyring(pub &'static str);

impl OsKeyring {
    pub fn current() -> Self {
        Self(KEYRING_SERVICE)
    }
    pub fn legacy() -> Self {
        Self("dev.riotswitcher.app")
    }
}

impl SecretStore for OsKeyring {
    fn set(&self, id: &str, secret: &str) -> AppResult<()> {
        Ok(keyring::Entry::new(self.0, id)?.set_password(secret)?)
    }
    fn get(&self, id: &str) -> AppResult<Zeroizing<String>> {
        Ok(Zeroizing::new(keyring::Entry::new(self.0, id)?.get_password()?))
    }
    fn delete(&self, id: &str) -> AppResult<()> {
        match keyring::Entry::new(self.0, id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

/// Copies accounts saved by builds that used the old app name. Does nothing once
/// the new data folder has accounts.
pub fn migrate_legacy(new_dir: &Path, old_dir: &Path, old: &dyn SecretStore, new: &dyn SecretStore) -> AppResult<()> {
    let old_file = old_dir.join("accounts.json");
    if new_dir.join("accounts.json").exists() || !old_file.exists() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&old_file)?;
    let accounts: Vec<Account> = serde_json::from_str(&text).map_err(|e| AppError::Vault(e.to_string()))?;
    for id in accounts.iter().map(|a| a.id.as_str()).chain([VALORANT_KEY_ID]) {
        if let Ok(secret) = old.get(id) {
            new.set(id, &secret)?;
        }
    }
    std::fs::create_dir_all(new_dir)?;
    if old_dir.join("settings.json").exists() {
        std::fs::copy(old_dir.join("settings.json"), new_dir.join("settings.json"))?;
    }
    std::fs::write(new_dir.join("accounts.json"), text)?;
    Ok(())
}

pub struct Vault {
    file: PathBuf,
    accounts: Mutex<Vec<Account>>,
    secrets: Box<dyn SecretStore>,
}

impl Vault {
    pub fn open(dir: &Path, secrets: Box<dyn SecretStore>) -> AppResult<Self> {
        std::fs::create_dir_all(dir)?;
        let file = dir.join("accounts.json");
        let accounts = match std::fs::read_to_string(&file) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| AppError::Vault(e.to_string()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        let mut accounts: Vec<Account> = accounts;
        for a in &mut accounts {
            a.games = normalize_games(&a.games, a.default_game);
        }
        Ok(Self { file, accounts: Mutex::new(accounts), secrets })
    }

    fn save(&self, accounts: &[Account]) -> AppResult<()> {
        let json = serde_json::to_string_pretty(accounts).map_err(|e| AppError::Vault(e.to_string()))?;
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(tmp, &self.file)?;
        Ok(())
    }

    pub fn list(&self) -> Vec<Account> {
        self.accounts.lock().unwrap().clone()
    }

    pub fn get(&self, id: &str) -> AppResult<Account> {
        self.list().into_iter().find(|a| a.id == id).ok_or(AppError::AccountNotFound)
    }

    pub fn password(&self, id: &str) -> AppResult<Zeroizing<String>> {
        self.secrets.get(id)
    }

    pub fn add(&self, input: AccountInput) -> AppResult<Account> {
        let password = Zeroizing::new(
            input.password.filter(|p| !p.is_empty()).ok_or_else(|| AppError::Unknown("Password is required.".into()))?,
        );
        let account = Account {
            id: uuid::Uuid::new_v4().to_string(),
            label: input.label.trim().to_string(),
            username: input.username.trim().to_string(),
            games: normalize_games(&input.games, input.default_game),
            default_game: input.default_game,
            color: input.color,
            riot_id: clean(input.riot_id),
            region: clean(input.region),
            notes: clean(input.notes),
            info: AccountInfo::default(),
        };
        self.secrets.set(&account.id, &password)?;
        let mut accounts = self.accounts.lock().unwrap();
        accounts.push(account.clone());
        if let Err(e) = self.save(&accounts) {
            accounts.pop();
            let _ = self.secrets.delete(&account.id);
            return Err(e);
        }
        Ok(account)
    }

    pub fn update(&self, id: &str, input: AccountInput) -> AppResult<Account> {
        let mut accounts = self.accounts.lock().unwrap();
        let acc = accounts.iter_mut().find(|a| a.id == id).ok_or(AppError::AccountNotFound)?;
        let (riot_id, region) = (clean(input.riot_id), clean(input.region));
        // Cached facts belong to one player: drop them if that changes.
        if !acc.username.eq_ignore_ascii_case(input.username.trim()) {
            acc.info = AccountInfo::default();
        } else if acc.riot_id != riot_id || acc.region != region {
            (acc.info.lol, acc.info.tft, acc.info.valorant) = (None, None, None);
        }
        acc.riot_id = riot_id;
        acc.region = region;
        acc.label = input.label.trim().to_string();
        acc.username = input.username.trim().to_string();
        acc.default_game = input.default_game;
        acc.games = normalize_games(&input.games, input.default_game);
        acc.color = input.color;
        acc.notes = clean(input.notes);
        let updated = acc.clone();
        if let Some(p) = input.password.filter(|p| !p.is_empty()) {
            let p = Zeroizing::new(p);
            self.secrets.set(id, &p)?;
        }
        self.save(&accounts)?;
        Ok(updated)
    }

    /// Changes one account under the lock and saves if `change` says so.
    pub fn modify(&self, id: &str, change: impl FnOnce(&mut Account) -> bool) -> AppResult<bool> {
        let mut accounts = self.accounts.lock().unwrap();
        let acc = accounts.iter_mut().find(|a| a.id == id).ok_or(AppError::AccountNotFound)?;
        let changed = change(acc);
        self.save(&accounts)?;
        Ok(changed)
    }

    pub fn set_valorant_key(&self, key: &str) -> AppResult<()> {
        if key.is_empty() {
            self.secrets.delete(VALORANT_KEY_ID)
        } else {
            self.secrets.set(VALORANT_KEY_ID, key)
        }
    }

    pub fn valorant_key(&self) -> AppResult<Zeroizing<String>> {
        self.secrets.get(VALORANT_KEY_ID)
    }

    pub fn remove(&self, id: &str) -> AppResult<()> {
        let mut accounts = self.accounts.lock().unwrap();
        let before = accounts.len();
        accounts.retain(|a| a.id != id);
        if accounts.len() == before {
            return Err(AppError::AccountNotFound);
        }
        self.save(&accounts)?;
        self.secrets.delete(id)
    }

    /// Every account with its password, for an encrypted backup.
    pub fn export_entries(&self) -> AppResult<Vec<BackupEntry>> {
        self.list()
            .into_iter()
            .map(|account| {
                let password = self.secrets.get(&account.id)?;
                Ok(BackupEntry { account, password: password.to_string() })
            })
            .collect()
    }

    /// Adds backed-up accounts. One whose username is already saved is skipped.
    /// Returns (added, skipped).
    pub fn import_entries(&self, entries: Vec<BackupEntry>) -> AppResult<(usize, usize)> {
        let (mut added, mut skipped) = (0, 0);
        for e in entries {
            let exists = self.list().iter().any(|a| a.username.eq_ignore_ascii_case(&e.account.username));
            if exists || e.password.is_empty() {
                skipped += 1;
                continue;
            }
            let a = e.account;
            let password = Zeroizing::new(e.password);
            let new = self.add(AccountInput {
                label: a.label,
                username: a.username,
                password: Some(password.to_string()),
                default_game: a.default_game,
                games: a.games,
                color: a.color,
                riot_id: a.riot_id,
                region: a.region,
                notes: a.notes,
            })?;
            let info = a.info;
            self.modify(&new.id, |n| {
                n.info = info;
                true
            })?;
            added += 1;
        }
        Ok((added, skipped))
    }

    pub fn reorder(&self, ids: &[String]) -> AppResult<()> {
        let mut accounts = self.accounts.lock().unwrap();
        accounts.sort_by_key(|a| ids.iter().position(|i| *i == a.id).unwrap_or(usize::MAX));
        self.save(&accounts)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct MemStore(pub Mutex<HashMap<String, String>>);
    impl SecretStore for MemStore {
        fn set(&self, id: &str, s: &str) -> AppResult<()> {
            self.0.lock().unwrap().insert(id.into(), s.into());
            Ok(())
        }
        fn get(&self, id: &str) -> AppResult<Zeroizing<String>> {
            self.0.lock().unwrap().get(id).cloned().map(Zeroizing::new).ok_or(AppError::AccountNotFound)
        }
        fn delete(&self, id: &str) -> AppResult<()> {
            self.0.lock().unwrap().remove(id);
            Ok(())
        }
    }

    fn input(label: &str, pw: Option<&str>) -> AccountInput {
        AccountInput {
            label: label.into(),
            username: format!("{label}_user"),
            password: pw.map(Into::into),
            default_game: Some(Game::Valorant),
            games: vec![Game::Valorant],
            color: None,
            riot_id: Some("A#1".into()),
            region: Some("euw".into()),
            notes: None,
        }
    }

    #[test]
    fn cached_ranks_follow_the_riot_id() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::open(dir.path(), Box::new(MemStore::default())).unwrap();
        let a = v.add(input("a", Some("1"))).unwrap();
        v.modify(&a.id, |a| {
            a.info.lol = Some(Rank { name: "Gold".into(), points: None, wins: None, losses: None, fetched_at: 1 });
            true
        })
        .unwrap();
        assert!(v.update(&a.id, input("a", None)).unwrap().info.lol.is_some());
        let mut moved = input("a", None);
        moved.region = Some("na".into());
        assert!(v.update(&a.id, moved).unwrap().info.lol.is_none());
    }

    #[test]
    fn roundtrip_and_no_secrets_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::open(dir.path(), Box::new(MemStore::default())).unwrap();
        let a = v.add(input("valo", Some("hunter2"))).unwrap();
        assert_eq!(&*v.password(&a.id).unwrap(), "hunter2");

        let on_disk = std::fs::read_to_string(dir.path().join("accounts.json")).unwrap();
        assert!(on_disk.contains("valo_user"));
        assert!(!on_disk.contains("hunter2"));

        v.update(&a.id, input("valo2", None)).unwrap();
        assert_eq!(&*v.password(&a.id).unwrap(), "hunter2", "password kept when not provided");
        v.update(&a.id, input("valo2", Some("new"))).unwrap();
        assert_eq!(&*v.password(&a.id).unwrap(), "new");

        v.remove(&a.id).unwrap();
        assert!(v.password(&a.id).is_err());
        assert!(v.list().is_empty());
    }

    #[test]
    fn persists_and_reorders() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::open(dir.path(), Box::new(MemStore::default())).unwrap();
        let a = v.add(input("a", Some("1"))).unwrap();
        let b = v.add(input("b", Some("2"))).unwrap();
        v.reorder(&[b.id.clone(), a.id.clone()]).unwrap();
        let v2 = Vault::open(dir.path(), Box::new(MemStore::default())).unwrap();
        let labels: Vec<_> = v2.list().into_iter().map(|a| a.label).collect();
        assert_eq!(labels, ["b", "a"]);
    }

    #[test]
    fn migrates_old_accounts_once() {
        let (old_dir, new_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (old, new) = (MemStore::default(), MemStore::default());
        old.set("x", "pw").unwrap();
        let json = r#"[{"id":"x","label":"a","username":"u","default_game":null}]"#;
        std::fs::write(old_dir.path().join("accounts.json"), json).unwrap();
        migrate_legacy(new_dir.path(), old_dir.path(), &old, &new).unwrap();
        assert_eq!(&*new.get("x").unwrap(), "pw");
        std::fs::write(old_dir.path().join("accounts.json"), "[]").unwrap();
        migrate_legacy(new_dir.path(), old_dir.path(), &old, &new).unwrap();
        let v = Vault::open(new_dir.path(), Box::new(MemStore::default())).unwrap();
        assert_eq!(v.list().len(), 1, "existing accounts are never overwritten");
    }

    #[test]
    fn backup_entries_roundtrip_and_skip_duplicates() {
        let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let v1 = Vault::open(d1.path(), Box::new(MemStore::default())).unwrap();
        let mut i = input("a", Some("pw1"));
        i.notes = Some("  smurf  ".into());
        v1.add(i).unwrap();
        v1.add(input("b", Some("pw2"))).unwrap();
        let entries = v1.export_entries().unwrap();

        let v2 = Vault::open(d2.path(), Box::new(MemStore::default())).unwrap();
        v2.add(input("b", Some("other"))).unwrap();
        assert_eq!(v2.import_entries(entries).unwrap(), (1, 1));
        let a = v2.list().into_iter().find(|a| a.label == "a").unwrap();
        assert_eq!(a.notes.as_deref(), Some("smurf"));
        assert_eq!(&*v2.password(&a.id).unwrap(), "pw1");
    }

    #[test]
    fn games_are_ordered_deduplicated_and_include_the_main_game() {
        use Game::*;
        assert_eq!(normalize_games(&[Tft, Valorant, Tft], None), [Valorant, Tft]);
        assert_eq!(normalize_games(&[Tft], Some(LeagueOfLegends)), [LeagueOfLegends, Tft]);
        // Old saves: no list yet.
        assert_eq!(normalize_games(&[], Some(Tft)), [Tft]);
        assert_eq!(normalize_games(&[], None), Game::ALL);
    }

    #[test]
    fn old_accounts_without_games_get_their_main_game_on_open() {
        let dir = tempfile::tempdir().unwrap();
        let json = r#"[{"id":"x","label":"a","username":"u","default_game":"tft"},{"id":"y","label":"b","username":"v","default_game":null}]"#;
        std::fs::write(dir.path().join("accounts.json"), json).unwrap();
        let v = Vault::open(dir.path(), Box::new(MemStore::default())).unwrap();
        let list = v.list();
        assert_eq!(list[0].games, [Game::Tft]);
        assert_eq!(list[1].games, Game::ALL);
    }

    #[test]
    fn add_requires_password() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::open(dir.path(), Box::new(MemStore::default())).unwrap();
        assert!(v.add(input("x", None)).is_err());
        assert!(v.add(input("x", Some(""))).is_err());
    }
}
