// Keeps the bundled Viento HUD mod in compatible profiles (Fabric/Quilt 1.21.4 and 26.3)
// when enabled, and removes only that file when disabled or incompatible.

use crate::download;
use crate::error::{AppError, AppResult};
use crate::modrinth;
use reqwest::Client;
use std::path::Path;
use tauri::{AppHandle, Manager};

const FILE: &str = "viento-hud.jar";
const FABRIC_API: &str = "P7dR8mSH";
/// Game version -> bundled jar. 1.21.4 uses the Yarn build (client-mod), 26.x the Mojang-names build (client-mod-26).
pub const BUILDS: &[(&str, &str)] = &[("1.21.4", "resources/viento-hud.jar"), ("26.3", "resources/viento-hud-26.3.jar")];

fn bundled_jar(mc: &str) -> Option<&'static str> {
    BUILDS.iter().find(|(v, _)| *v == mc).map(|(_, p)| *p)
}

pub fn supported(mc: &str, loader: &str) -> bool {
    (loader == "fabric" || loader == "quilt") && bundled_jar(mc).is_some()
}

pub async fn ensure(app: &AppHandle, http: &Client, profile_dir: &Path, mc: &str, loader: &str, enabled: bool, mode: &str) -> AppResult<()> {
    let target = profile_dir.join("mods").join(FILE);
    // Tell the mod which performance mode is active (Normal-only modules are locked in Light).
    let cfg = profile_dir.join("config");
    if std::fs::create_dir_all(&cfg).is_ok() {
        let _ = std::fs::write(cfg.join("viento-hud-launcher.json"), format!("{{\"mode\":\"{mode}\"}}\n"));
    }
    if !(enabled && supported(mc, loader)) {
        for p in [target.clone(), target.with_extension("jar.disabled")] {
            if p.is_file() {
                std::fs::remove_file(&p).map_err(|e| AppError::Storage(e.to_string()))?;
            }
        }
        return Ok(());
    }
    if target.with_extension("jar.disabled").is_file() {
        return Ok(()); // the player disabled it in the Mods page: respect that
    }
    let src = app
        .path()
        .resolve(bundled_jar(mc).unwrap_or_default(), tauri::path::BaseDirectory::Resource)
        .map_err(|e| AppError::Other(e.to_string()))?;
    let bundled = std::fs::read(&src).map_err(|e| AppError::Storage(format!("bundled HUD mod missing: {e}")))?;
    let current = std::fs::read(&target).ok();
    if current.as_deref().map(download::sha1_hex) != Some(download::sha1_hex(&bundled)) {
        std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| AppError::Storage(e.to_string()))?;
        std::fs::write(&target, &bundled).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    // The HUD mod needs Fabric API.
    let has_api = modrinth::list_installed(http, profile_dir, mc, loader, false)
        .await
        .unwrap_or_default()
        .iter()
        .any(|f| f.project_id.as_deref() == Some(FABRIC_API));
    if !has_api {
        modrinth::install(app, http, profile_dir, "mod", mc, loader, "fabric-api", None).await?;
    }
    Ok(())
}
