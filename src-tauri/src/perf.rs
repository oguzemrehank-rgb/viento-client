// Performance mode: "light" adds well-known optimization mods (Fabric/Quilt) and lowers a few
// heavy video options; "normal" undoes exactly what light mode did and nothing else.
//
// State per profile: <profile>/.viento/perf.json
//   { "mods": ["sodium-x.jar", ...],            files Viento added (never user files)
//     "options": { "renderDistance": ["12","8"] } key -> [value before, value Viento set] }
// Reverting restores an option only if it still has the value Viento set, so later
// changes the player made in-game are kept.

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use crate::modrinth;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use tauri::AppHandle;

/// Modrinth slugs of the light pack (client-side, widely compatible, no gameplay changes).
const LIGHT_MODS: &[&str] = &["sodium", "lithium", "ferrite-core", "entityculling", "immediatelyfast", "modernfix"];

/// Video options lowered in light mode.
const LIGHT_OPTIONS: &[(&str, &str)] = &[
    ("renderDistance", "8"),
    ("simulationDistance", "6"),
    ("graphicsMode", "0"),
    ("particles", "2"),
    ("renderClouds", "\"false\""),
    ("entityShadows", "false"),
    ("biomeBlendRadius", "0"),
    ("mipmapLevels", "0"),
];

#[derive(Serialize, Deserialize, Default)]
struct PerfState {
    #[serde(default)]
    mods: Vec<String>,
    #[serde(default)]
    options: BTreeMap<String, (Option<String>, String)>,
}

fn state_path(profile_dir: &Path) -> std::path::PathBuf {
    profile_dir.join(".viento").join("perf.json")
}

fn load_state(profile_dir: &Path) -> PerfState {
    std::fs::read_to_string(state_path(profile_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(profile_dir: &Path, s: &PerfState) -> AppResult<()> {
    let p = state_path(profile_dir);
    if s.mods.is_empty() && s.options.is_empty() {
        let _ = std::fs::remove_file(&p);
        return Ok(());
    }
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::write(&p, serde_json::to_vec_pretty(s).unwrap()).map_err(|e| AppError::Storage(e.to_string()))
}

// ------------------------------------------------------------ options.txt

fn read_options(profile_dir: &Path) -> Vec<String> {
    std::fs::read_to_string(profile_dir.join("options.txt"))
        .map(|s| s.lines().map(String::from).collect())
        .unwrap_or_default()
}

fn get_opt(lines: &[String], key: &str) -> Option<String> {
    lines.iter().find_map(|l| l.split_once(':').filter(|(k, _)| *k == key).map(|(_, v)| v.to_string()))
}

fn set_opt(lines: &mut Vec<String>, key: &str, value: Option<&str>) {
    let pos = lines.iter().position(|l| l.split_once(':').map(|(k, _)| k == key).unwrap_or(false));
    match (pos, value) {
        (Some(i), Some(v)) => lines[i] = format!("{key}:{v}"),
        (Some(i), None) => {
            lines.remove(i);
        }
        (None, Some(v)) => lines.push(format!("{key}:{v}")),
        (None, None) => {}
    }
}

fn write_options(profile_dir: &Path, lines: &[String]) -> AppResult<()> {
    std::fs::create_dir_all(profile_dir).map_err(|e| AppError::Storage(e.to_string()))?;
    let mut text = lines.join("\n");
    text.push('\n');
    std::fs::write(profile_dir.join("options.txt"), text).map_err(|e| AppError::Storage(e.to_string()))
}

fn apply_light_options(profile_dir: &Path, st: &mut PerfState) -> AppResult<()> {
    let mut lines = read_options(profile_dir);
    for (k, v) in LIGHT_OPTIONS {
        let before = get_opt(&lines, k);
        if !st.options.contains_key(*k) {
            st.options.insert(k.to_string(), (before, v.to_string()));
        }
        set_opt(&mut lines, k, Some(v));
    }
    write_options(profile_dir, &lines)
}

fn revert_options(profile_dir: &Path, st: &mut PerfState) -> AppResult<()> {
    if st.options.is_empty() {
        return Ok(());
    }
    let mut lines = read_options(profile_dir);
    for (k, (before, set)) in std::mem::take(&mut st.options) {
        // Keep the player's own later change.
        if get_opt(&lines, &k).as_deref() == Some(set.as_str()) {
            set_opt(&mut lines, &k, before.as_deref());
        }
    }
    write_options(profile_dir, &lines)
}

// ------------------------------------------------------------ apply

/// Makes the profile match `mode` ("light" | "normal"). Safe to call repeatedly.
pub async fn apply(app: &AppHandle, http: &Client, profile_dir: &Path, mc: &str, loader: &str, mode: &str) -> AppResult<()> {
    let mut st = load_state(profile_dir);
    let mods_dir = profile_dir.join("mods");

    if mode == "light" {
        if loader == "fabric" || loader == "quilt" {
            let present: HashSet<String> = modrinth::list_installed(http, profile_dir, mc, loader, false)
                .await
                .unwrap_or_default()
                .into_iter()
                .filter_map(|f| f.project_id)
                .collect();
            let mut jobs = vec![];
            for slug in LIGHT_MODS {
                let Ok(versions) = modrinth::compatible_versions(http, slug, "mod", mc, loader).await else { continue };
                let Some(v) = versions.into_iter().next() else { continue }; // not available for this version
                if present.contains(&v.project_id) {
                    continue; // player already has it: not ours to manage
                }
                let Some(f) = v.files.iter().find(|f| f.primary).or_else(|| v.files.first()) else { continue };
                if st.mods.contains(&f.filename) {
                    continue;
                }
                jobs.push(Job { url: f.url.clone(), path: mods_dir.join(&f.filename), sha1: f.hashes.get("sha1").cloned(), size: Some(f.size) });
                st.mods.push(f.filename.clone());
            }
            download::run(app, http, "perf", jobs).await?;
        }
        apply_light_options(profile_dir, &mut st)?;
    } else {
        for m in std::mem::take(&mut st.mods) {
            for name in [m.clone(), format!("{m}.disabled")] {
                let p = mods_dir.join(&name);
                if p.is_file() {
                    std::fs::remove_file(&p).map_err(|e| AppError::Storage(e.to_string()))?;
                }
            }
        }
        revert_options(profile_dir, &mut st)?;
    }
    save_state(profile_dir, &st)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_roundtrip_keeps_player_changes() {
        let dir = std::env::temp_dir().join(format!("viento-perf-{}", crate::profiles::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("options.txt"), "version:4189\nrenderDistance:16\nparticles:0\nkey_key.jump:key.keyboard.space\n").unwrap();

        let mut st = PerfState::default();
        apply_light_options(&dir, &mut st).unwrap();
        let lines = read_options(&dir);
        assert_eq!(get_opt(&lines, "renderDistance").as_deref(), Some("8"));
        assert_eq!(get_opt(&lines, "key_key.jump").as_deref(), Some("key.keyboard.space"), "other keys untouched");

        // Player changes particles in-game after light mode.
        let mut lines = read_options(&dir);
        set_opt(&mut lines, "particles", Some("1"));
        write_options(&dir, &lines).unwrap();

        revert_options(&dir, &mut st).unwrap();
        let lines = read_options(&dir);
        assert_eq!(get_opt(&lines, "renderDistance").as_deref(), Some("16"), "restored");
        assert_eq!(get_opt(&lines, "particles").as_deref(), Some("1"), "player's own change kept");
        assert_eq!(get_opt(&lines, "entityShadows"), None, "keys that did not exist are removed again");
        assert_eq!(get_opt(&lines, "version").as_deref(), Some("4189"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
