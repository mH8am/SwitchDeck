//! Encrypted backup files: every account with its password, sealed with a passphrase.
//! Key = Argon2id(passphrase, random salt); cipher = XChaCha20-Poly1305 with a random nonce.

use crate::error::{AppError, AppResult};
use crate::vault::BackupEntry;
use argon2::Argon2;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::aead::{rand_core::RngCore, Aead, KeyInit, OsRng};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const FORMAT: &str = "switchdeck-backup";
pub const MIN_PASSPHRASE: usize = 8;

#[derive(Serialize, Deserialize)]
struct BackupFile {
    format: String,
    version: u32,
    salt: String,
    nonce: String,
    data: String,
}

fn key(passphrase: &str, salt: &[u8]) -> AppResult<Zeroizing<[u8; 32]>> {
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|e| AppError::Unknown(e.to_string()))?;
    Ok(key)
}

pub fn seal(entries: &[BackupEntry], passphrase: &str) -> AppResult<String> {
    if passphrase.chars().count() < MIN_PASSPHRASE {
        return Err(AppError::Unknown(format!("Use a backup password of at least {MIN_PASSPHRASE} characters.")));
    }
    let plain = Zeroizing::new(serde_json::to_vec(entries).map_err(|e| AppError::Unknown(e.to_string()))?);
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);
    let k = key(passphrase, &salt)?;
    let data = XChaCha20Poly1305::new(k.as_ref().into())
        .encrypt(XNonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| AppError::Unknown("Could not encrypt the backup.".into()))?;
    let file = BackupFile {
        format: FORMAT.into(),
        version: 1,
        salt: B64.encode(salt),
        nonce: B64.encode(nonce),
        data: B64.encode(data),
    };
    serde_json::to_string_pretty(&file).map_err(|e| AppError::Unknown(e.to_string()))
}

pub fn open(text: &str, passphrase: &str) -> AppResult<Vec<BackupEntry>> {
    let not_backup = || AppError::Unknown("This file is not a SwitchDeck backup.".into());
    let file: BackupFile = serde_json::from_str(text).map_err(|_| not_backup())?;
    if file.format != FORMAT || file.version != 1 {
        return Err(not_backup());
    }
    let decode = |s: &str| B64.decode(s).map_err(|_| not_backup());
    let (salt, nonce, data) = (decode(&file.salt)?, decode(&file.nonce)?, decode(&file.data)?);
    if nonce.len() != 24 {
        return Err(not_backup());
    }
    let k = key(passphrase, &salt)?;
    let plain = Zeroizing::new(
        XChaCha20Poly1305::new(k.as_ref().into())
            .decrypt(XNonce::from_slice(&nonce), data.as_slice())
            .map_err(|_| AppError::Unknown("Wrong backup password, or the file is damaged.".into()))?,
    );
    serde_json::from_slice(&plain).map_err(|_| not_backup())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::{Account, AccountInfo};

    fn entry() -> BackupEntry {
        BackupEntry {
            account: Account {
                id: "x".into(),
                label: "Main".into(),
                username: "player".into(),
                default_game: None,
                games: vec![],
                color: None,
                riot_id: None,
                region: None,
                notes: None,
                info: AccountInfo::default(),
            },
            password: "hunter2".into(),
        }
    }

    #[test]
    fn roundtrip() {
        let text = seal(&[entry()], "correct horse").unwrap();
        assert!(!text.contains("hunter2") && !text.contains("player"));
        let back = open(&text, "correct horse").unwrap();
        assert_eq!(back[0].password, "hunter2");
        assert_eq!(back[0].account.username, "player");
    }

    #[test]
    fn wrong_passphrase_and_short_passphrase() {
        let text = seal(&[entry()], "correct horse").unwrap();
        assert!(open(&text, "wrong horse!").is_err());
        assert!(seal(&[entry()], "short").is_err());
        assert!(open("{}", "correct horse").is_err());
    }
}
