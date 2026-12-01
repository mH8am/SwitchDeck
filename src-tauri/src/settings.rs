//! App preferences and the optional master PIN (argon2 hash, never the PIN itself).

use crate::error::{AppError, AppResult};
use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Launch the account's default game after signing in.
    pub launch_game_after_login: bool,
    /// Show the app when the user signs out of the Riot Client.
    pub show_on_logout: bool,
    /// The key itself is in the OS secure store.
    #[serde(default)]
    pub has_valorant_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_hash: Option<String>,
    /// Send anonymous usage stats (install and app start, with OS and app version).
    #[serde(default = "yes")]
    pub usage_stats: bool,
    /// The one-time `install` event has been sent.
    #[serde(default)]
    pub install_reported: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            launch_game_after_login: true,
            show_on_logout: true,
            has_valorant_key: false,
            pin_hash: None,
            usage_stats: true,
            install_reported: false,
        }
    }
}

/// What the UI sees (no hash).
#[derive(Debug, Clone, Serialize)]
pub struct PublicSettings {
    pub launch_game_after_login: bool,
    pub show_on_logout: bool,
    pub has_pin: bool,
    pub has_valorant_key: bool,
    pub usage_stats: bool,
}

impl Settings {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join("settings.json")
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(Self::path(dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> AppResult<()> {
        let json = serde_json::to_string_pretty(self).map_err(|e| AppError::Unknown(e.to_string()))?;
        std::fs::write(Self::path(dir), json)?;
        Ok(())
    }

    pub fn public(&self) -> PublicSettings {
        PublicSettings {
            launch_game_after_login: self.launch_game_after_login,
            show_on_logout: self.show_on_logout,
            has_pin: self.pin_hash.is_some(),
            has_valorant_key: self.has_valorant_key,
            usage_stats: self.usage_stats,
        }
    }

    pub fn set_pin(&mut self, pin: Option<&str>) -> AppResult<()> {
        self.pin_hash = match pin.filter(|p| !p.is_empty()) {
            None => None,
            Some(p) => {
                let salt = SaltString::generate(&mut OsRng);
                Some(
                    Argon2::default()
                        .hash_password(p.as_bytes(), &salt)
                        .map_err(|e| AppError::Unknown(e.to_string()))?
                        .to_string(),
                )
            }
        };
        Ok(())
    }

    pub fn verify_pin(&self, pin: &str) -> bool {
        match &self.pin_hash {
            None => true,
            Some(h) => PasswordHash::new(h)
                .map(|parsed| Argon2::default().verify_password(pin.as_bytes(), &parsed).is_ok())
                .unwrap_or(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_roundtrip() {
        let mut s = Settings::default();
        assert!(s.verify_pin("anything"));
        s.set_pin(Some("1234")).unwrap();
        assert!(s.verify_pin("1234"));
        assert!(!s.verify_pin("0000"));
        assert!(!s.pin_hash.as_ref().unwrap().contains("1234"));
        s.set_pin(None).unwrap();
        assert!(!s.public().has_pin);
    }
}
