// Account list stored as JSON in the app config dir.
// Refresh tokens are encrypted with DPAPI; Minecraft access tokens stay in memory only.

use crate::dpapi;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct StoredAccount {
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
    /// DPAPI-encrypted Microsoft refresh token (base64).
    pub refresh_token_enc: String,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Store {
    pub active: Option<String>,
    pub accounts: Vec<StoredAccount>,
}

/// What the UI sees: never contains tokens.
#[derive(Serialize, Clone)]
pub struct AccountView {
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
    pub active: bool,
}

impl Store {
    pub fn views(&self) -> Vec<AccountView> {
        self.accounts
            .iter()
            .map(|a| AccountView {
                uuid: a.uuid.clone(),
                name: a.name.clone(),
                skin_url: a.skin_url.clone(),
                active: self.active.as_deref() == Some(a.uuid.as_str()),
            })
            .collect()
    }

    pub fn upsert(&mut self, uuid: &str, name: &str, skin_url: Option<String>, refresh_token: &str) -> AppResult<()> {
        let enc = dpapi::encrypt_string(refresh_token).map_err(AppError::Storage)?;
        let acc = StoredAccount {
            uuid: uuid.to_string(),
            name: name.to_string(),
            skin_url,
            refresh_token_enc: enc,
        };
        match self.accounts.iter_mut().find(|a| a.uuid == uuid) {
            Some(existing) => *existing = acc,
            None => self.accounts.push(acc),
        }
        self.active = Some(uuid.to_string());
        Ok(())
    }

    pub fn refresh_token(&self, uuid: &str) -> AppResult<String> {
        let a = self.accounts.iter().find(|a| a.uuid == uuid).ok_or(AppError::AccountNotFound)?;
        dpapi::decrypt_string(&a.refresh_token_enc).map_err(AppError::Storage)
    }

    pub fn remove(&mut self, uuid: &str) {
        self.accounts.retain(|a| a.uuid != uuid);
        if self.active.as_deref() == Some(uuid) {
            self.active = self.accounts.first().map(|a| a.uuid.clone());
        }
    }

    pub fn set_active(&mut self, uuid: &str) -> AppResult<()> {
        if !self.accounts.iter().any(|a| a.uuid == uuid) {
            return Err(AppError::AccountNotFound);
        }
        self.active = Some(uuid.to_string());
        Ok(())
    }
}

pub fn load(path: &PathBuf) -> Store {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &PathBuf, store: &Store) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_string_pretty(store).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::write(&tmp, data).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::rename(&tmp, path).map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(())
}
