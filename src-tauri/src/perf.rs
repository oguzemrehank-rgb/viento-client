// Smart optimization + performance mode.
// - Optimization on: core optimization mods are always added, plus mods/options for the PC's weak
//   areas (see hardware.rs). Off: everything Viento added is removed again.
// - "light" mode additionally lowers the heavy video options in LIGHT_OPTIONS.
//
// State per profile: <profile>/.viento/perf.json
//   { "by_slug": {"sodium": "sodium-x.jar", ...},  files Viento added (never user files)
//     "options": { "renderDistance": ["12","8"] } key -> [value before, value Viento set] }
// Reverting restores an option only if it still has the value Viento set, so later
// changes the player made in-game are kept.

use crate::error::{AppError, AppResult};
use crate::modrinth;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use tauri::AppHandle;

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
    /// Old format (before smart optimization): file names only. Migrated on the next apply.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    mods: Vec<String>,
    /// Modrinth slug -> file Viento added.
    #[serde(default)]
    by_slug: BTreeMap<String, String>,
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
    if s.mods.is_empty() && s.by_slug.is_empty() && s.options.is_empty() {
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

#[cfg(test)]
fn apply_light_options(profile_dir: &Path, st: &mut PerfState) -> AppResult<()> {
    apply_options(profile_dir, st, LIGHT_OPTIONS)
}

fn apply_options(profile_dir: &Path, st: &mut PerfState, wanted: &[(&str, &str)]) -> AppResult<()> {
    let mut lines = read_options(profile_dir);
    for (k, v) in wanted {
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

fn remove_file_variants(mods_dir: &Path, name: &str) -> AppResult<()> {
    for n in [name.to_string(), format!("{name}.disabled")] {
        let p = mods_dir.join(&n);
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| AppError::Storage(e.to_string()))?;
        }
    }
    Ok(())
}

/// Makes the profile match the plan. `mods`: Modrinth slugs Viento should provide (empty = none),
/// `options`: video options to set; light mode adds LIGHT_OPTIONS. Safe to call repeatedly.
pub async fn apply(
    app: &AppHandle,
    http: &Client,
    profile_dir: &Path,
    mc: &str,
    loader: &str,
    mode: &str,
    mods: &[&str],
    options: &[(&str, &str)],
) -> AppResult<()> {
    let mut st = load_state(profile_dir);
    let mods_dir = profile_dir.join("mods");
    let modded = matches!(loader, "fabric" | "quilt" | "neoforge");
    let wanted: Vec<&str> = if modded { mods.to_vec() } else { vec![] };

    // Old format: drop the light-pack files once, the plan below adds what is needed again.
    for m in std::mem::take(&mut st.mods) {
        remove_file_variants(&mods_dir, &m)?;
    }

    // Remove what Viento added earlier and is not wanted any more.
    let stale: Vec<String> = st.by_slug.keys().filter(|k| !wanted.contains(&k.as_str())).cloned().collect();
    for slug in stale {
        if let Some(f) = st.by_slug.remove(&slug) {
            remove_file_variants(&mods_dir, &f)?;
        }
    }

    // Add the missing ones (skip mods the player installed themselves and mods without a build).
    if !wanted.is_empty() {
        let present: HashSet<String> = modrinth::list_installed(http, profile_dir, mc, loader, false)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter_map(|f| f.project_id)
            .collect();
        for slug in &wanted {
            if let Some(f) = st.by_slug.get(*slug) {
                if mods_dir.join(f).is_file() || mods_dir.join(format!("{f}.disabled")).is_file() {
                    continue; // ours, still there (or disabled by the player: respect that)
                }
            }
            let Ok(versions) = modrinth::compatible_versions(http, slug, "mod", mc, loader).await else { continue };
            let Some(v) = versions.into_iter().next() else { continue }; // no build for this version/loader
            if present.contains(&v.project_id) && !st.by_slug.contains_key(*slug) {
                continue; // player already has it: not ours to manage
            }
            // Installs the mod and its required dependencies (Fabric API, Cloth Config...).
            // Dependencies are shared with other mods, so Viento leaves them in place later.
            match modrinth::install(app, http, profile_dir, "mod", mc, loader, &v.project_id, Some(&v.id)).await {
                Ok(names) => {
                    if let Some(main) = names.first() {
                        st.by_slug.insert(slug.to_string(), main.clone());
                    }
                }
                Err(e) => eprintln!("optimization mod {slug} skipped: {e}"),
            }
        }
    }

    // Video options: revert everything Viento set, then set the wanted list again.
    revert_options(profile_dir, &mut st)?;
    let mut opts: Vec<(&str, &str)> = options.to_vec();
    if mode == "light" {
        for (k, v) in LIGHT_OPTIONS {
            opts.retain(|(ok, _)| ok != k);
            opts.push((k, v));
        }
    }
    if !opts.is_empty() {
        apply_options(profile_dir, &mut st, &opts)?;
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
