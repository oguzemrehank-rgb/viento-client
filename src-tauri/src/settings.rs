// Launcher settings (settings.json in the app config dir).

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    /// Where versions, libraries, assets, Java runtimes and instances live.
    /// None = default (see `default_data_dir`).
    pub data_dir: Option<String>,
    pub ram_mb: u32,
    pub extra_jvm_args: String,
    /// Download speed limit in KB/s (0 = unlimited).
    pub download_limit_kbps: u32,
    /// "light" | "normal"; None until the player picks one on first start.
    pub performance_mode: Option<String>,
    /// Add the Viento HUD mod to compatible profiles.
    pub viento_hud: bool,
    /// Discord Rich Presence ("Playing 1.21.4 Fabric").
    pub discord_rpc: bool,
    /// Emotecraft on Fabric/Quilt profiles.
    pub emotes: bool,
    /// Cosmetica (free capes/cosmetics, third-party servers) on Fabric/Quilt profiles.
    pub cosmetics: bool,
    /// Smart optimization: core optimization mods + mods/options for the PC's weak areas.
    pub optimization: bool,
    /// Last hardware scan (read locally, never sent anywhere).
    pub hardware: Option<crate::hardware::Hardware>,
    /// Weak areas, from the scan or chosen by the player.
    pub hw_categories: Option<crate::hardware::Categories>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            data_dir: None,
            ram_mb: 4096,
            extra_jvm_args: String::new(),
            download_limit_kbps: 0,
            performance_mode: None,
            viento_hud: true,
            discord_rpc: true,
            emotes: true,
            cosmetics: false,
            optimization: true,
            hardware: None,
            hw_categories: None,
        }
    }
}

pub fn is_ascii_path(p: &Path) -> bool {
    p.to_string_lossy().is_ascii()
}

/// Java and some mods break on non-ASCII paths (e.g. a Turkish user name),
/// so the default falls back to an ASCII folder when the app data dir is not ASCII.
pub fn default_data_dir(app_data: &Path) -> PathBuf {
    let p = app_data.join("data");
    if is_ascii_path(&p) {
        p
    } else {
        PathBuf::from(r"C:\VientoData")
    }
}

pub fn resolve_data_dir(s: &Settings, app_data: &Path) -> PathBuf {
    match s.data_dir.as_deref().map(str::trim) {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => default_data_dir(app_data),
    }
}

pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, s: &Settings) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    let data = serde_json::to_string_pretty(s).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::write(path, data).map_err(|e| AppError::Storage(e.to_string()))
}
