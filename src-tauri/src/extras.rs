// Optional free add-ons that Viento installs from Modrinth on Fabric/Quilt profiles:
// - Emotes: Emotecraft (GPL-3.0, no account server; players with Emotecraft see each other's emotes)
// - Cosmetics: Cosmetica (Apache-2.0, free capes/hats; talks to Cosmetica's own servers)
// Nothing here is sold. Viento only removes files it added itself (.viento/extras.json).

use crate::error::{AppError, AppResult};
use crate::modrinth;
use reqwest::Client;
use std::collections::BTreeMap;
use std::path::Path;
use tauri::AppHandle;

pub struct Extra {
    pub key: &'static str,
    pub project: &'static str,
}

pub const EMOTES: Extra = Extra { key: "emotes", project: "pZ2wrerK" }; // Emotecraft
pub const COSMETICS: Extra = Extra { key: "cosmetics", project: "s9hF9QGp" }; // Cosmetica

fn record_path(dir: &Path) -> std::path::PathBuf {
    dir.join(".viento").join("extras.json")
}

fn load(dir: &Path) -> BTreeMap<String, Vec<String>> {
    std::fs::read_to_string(record_path(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save(dir: &Path, rec: &BTreeMap<String, Vec<String>>) -> AppResult<()> {
    let p = record_path(dir);
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::write(&p, serde_json::to_string_pretty(rec).unwrap_or_default()).map_err(|e| AppError::Storage(e.to_string()))
}

/// Installs or removes one add-on so the profile matches the setting. Failures to find a
/// compatible version are not errors: the game still starts without the add-on.
pub async fn ensure(app: &AppHandle, http: &Client, dir: &Path, mc: &str, loader: &str, extra: &Extra, enabled: bool) -> AppResult<()> {
    let mut rec = load(dir);
    let mods = dir.join("mods");
    let ours = rec.get(extra.key).cloned().unwrap_or_default();
    let present = ours.iter().any(|f| mods.join(f).is_file() || mods.join(format!("{f}.disabled")).is_file());

    if !(enabled && (loader == "fabric" || loader == "quilt")) {
        if !ours.is_empty() {
            for f in &ours {
                let _ = std::fs::remove_file(mods.join(f));
                let _ = std::fs::remove_file(mods.join(format!("{f}.disabled")));
            }
            rec.remove(extra.key);
            save(dir, &rec)?;
        }
        return Ok(());
    }
    if present {
        return Ok(()); // already there (or disabled by the player in the Mods page: respect that)
    }
    // Already installed by the player themselves? Then leave it alone.
    let installed = modrinth::list_installed(http, dir, mc, loader, false).await.unwrap_or_default();
    if installed.iter().any(|f| f.project_id.as_deref() == Some(extra.project)) {
        return Ok(());
    }
    if modrinth::compatible_versions(http, extra.project, "mod", mc, loader).await.map(|v| v.is_empty()).unwrap_or(true) {
        return Ok(());
    }
    let names = modrinth::install(app, http, dir, "mod", mc, loader, extra.project, None).await?;
    // Record only the add-on itself; shared dependencies (Fabric API etc.) stay.
    if let Some(main) = names.first() {
        rec.insert(extra.key.to_string(), vec![main.clone()]);
        save(dir, &rec)?;
    }
    Ok(())
}
