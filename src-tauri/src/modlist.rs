// Mod list history of a profile: a snapshot of the enabled mods is taken at every launch
// (a new entry only when the list changed) and the exit result is counted on it.
// The crash assistant compares the current list with the last list that ran without a crash.
// Stored in <profile>/.viento/modlist-history.json (newest last, at most MAX entries).

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX: usize = 40;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ModEntry {
    /// Mod id (fabric/quilt/forge), or the file name without .jar when unknown.
    pub id: String,
    pub name: String,
    pub version: String,
    pub file: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Snapshot {
    /// First and last launch with this mod list (unix secs).
    pub first: u64,
    pub last: u64,
    pub launches: u32,
    pub ok: u32,
    pub crashes: u32,
    /// "running" | "ok" | "crash"
    pub last_result: String,
    pub mods: Vec<ModEntry>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Updated {
    pub id: String,
    pub name: String,
    pub from: String,
    pub to: String,
    pub file: String,
}

#[derive(Serialize, Clone, Default)]
pub struct Changes {
    pub added: Vec<ModEntry>,
    pub removed: Vec<ModEntry>,
    pub updated: Vec<Updated>,
}

#[derive(Serialize)]
pub struct SinceOk {
    /// Last launch of the list that worked (unix secs), 0 = never ran without a crash.
    pub since: u64,
    pub changes: Changes,
}

#[derive(Serialize)]
pub struct HistoryItem {
    pub first: u64,
    pub last: u64,
    pub launches: u32,
    pub ok: u32,
    pub crashes: u32,
    pub last_result: String,
    pub count: usize,
    /// Changes compared with the previous entry (empty for the oldest).
    pub changes: Changes,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file(profile_dir: &Path) -> PathBuf {
    profile_dir.join(".viento").join("modlist-history.json")
}

fn load(profile_dir: &Path) -> Vec<Snapshot> {
    std::fs::read_to_string(file(profile_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(profile_dir: &Path, list: &[Snapshot]) {
    let p = file(profile_dir);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// Version strings like "${file.jarVersion}" are placeholders: use the file name instead.
fn clean_version(v: &str, file: &str) -> String {
    if v.is_empty() || v.contains("${") {
        file.trim_end_matches(".jar").to_string()
    } else {
        v.to_string()
    }
}

/// Enabled mods of the profile (sorted by id). Empty when there is no mods folder.
pub fn scan(profile_dir: &Path) -> Vec<ModEntry> {
    let mut out: BTreeMap<String, ModEntry> = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(profile_dir.join("mods")) else { return vec![] };
    let re_id = Regex::new(r#"(?m)^\s*modId\s*=\s*"([^"]+)""#).unwrap();
    let re_name = Regex::new(r#"(?m)^\s*displayName\s*=\s*"([^"]+)""#).unwrap();
    let re_ver = Regex::new(r#"(?m)^\s*version\s*=\s*"([^"]+)""#).unwrap();
    for e in rd.filter_map(Result::ok) {
        let fname = e.file_name().to_string_lossy().into_owned();
        if !fname.ends_with(".jar") {
            continue;
        }
        let mut entry = ModEntry {
            id: fname.trim_end_matches(".jar").to_string(),
            name: fname.trim_end_matches(".jar").to_string(),
            version: String::new(),
            file: fname.clone(),
        };
        if let Ok(f) = std::fs::File::open(e.path()) {
            if let Ok(mut zip) = zip::ZipArchive::new(f) {
                let mut read = |name: &str| -> Option<String> {
                    let mut s = String::new();
                    zip.by_name(name).ok()?.read_to_string(&mut s).ok()?;
                    Some(s)
                };
                if let Some(v) = read("fabric.mod.json").and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok()) {
                    if let Some(id) = v["id"].as_str() {
                        entry.id = id.into();
                        entry.name = v["name"].as_str().unwrap_or(id).into();
                        entry.version = v["version"].as_str().unwrap_or("").into();
                    }
                } else if let Some(v) = read("quilt.mod.json").and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok()) {
                    let q = &v["quilt_loader"];
                    if let Some(id) = q["id"].as_str() {
                        entry.id = id.into();
                        entry.name = q["metadata"]["name"].as_str().unwrap_or(id).into();
                        entry.version = q["version"].as_str().unwrap_or("").into();
                    }
                } else if let Some(t) = read("META-INF/neoforge.mods.toml").or_else(|| read("META-INF/mods.toml")) {
                    // first [[mods]] block
                    let block = t.split("[[mods]]").nth(1).unwrap_or(&t);
                    if let Some(c) = re_id.captures(block) {
                        entry.id = c[1].to_string();
                        entry.name = re_name.captures(block).map(|c| c[1].to_string()).unwrap_or_else(|| entry.id.clone());
                        entry.version = re_ver.captures(block).map(|c| c[1].to_string()).unwrap_or_default();
                    }
                }
            }
        }
        entry.version = clean_version(&entry.version, &fname);
        // two jars with the same id: keep both apart
        let key = if out.contains_key(&entry.id) { format!("{}#{}", entry.id, fname) } else { entry.id.clone() };
        out.insert(key, entry);
    }
    out.into_values().collect()
}

pub fn diff(old: &[ModEntry], new: &[ModEntry]) -> Changes {
    let o: BTreeMap<&str, &ModEntry> = old.iter().map(|m| (m.id.as_str(), m)).collect();
    let n: BTreeMap<&str, &ModEntry> = new.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut c = Changes::default();
    for (id, m) in &n {
        match o.get(id) {
            None => c.added.push((*m).clone()),
            Some(prev) if prev.version != m.version => c.updated.push(Updated {
                id: m.id.clone(),
                name: m.name.clone(),
                from: prev.version.clone(),
                to: m.version.clone(),
                file: m.file.clone(),
            }),
            _ => {}
        }
    }
    for (id, m) in &o {
        if !n.contains_key(id) {
            c.removed.push((*m).clone());
        }
    }
    c
}

/// Called right before the game starts: adds a snapshot when the mod list changed.
pub fn record_launch(profile_dir: &Path) {
    if !profile_dir.join("mods").is_dir() {
        return;
    }
    let mods = scan(profile_dir);
    let mut list = load(profile_dir);
    let t = now();
    match list.last_mut() {
        Some(last) if last.mods == mods => {
            last.last = t;
            last.launches += 1;
            last.last_result = "running".into();
        }
        _ => list.push(Snapshot { first: t, last: t, launches: 1, ok: 0, crashes: 0, last_result: "running".into(), mods }),
    }
    if list.len() > MAX {
        let cut = list.len() - MAX;
        list.drain(..cut);
    }
    save(profile_dir, &list);
}

/// Called when the game process ends: exit code 0 = ok, anything else = crash.
pub fn record_exit(profile_dir: &Path, code: i32) {
    let mut list = load(profile_dir);
    let Some(last) = list.last_mut() else { return };
    if last.last_result != "running" {
        return;
    }
    if code == 0 {
        last.ok += 1;
        last.last_result = "ok".into();
    } else {
        last.crashes += 1;
        last.last_result = "crash".into();
    }
    save(profile_dir, &list);
}

/// Current mods compared with the newest list that ran without a crash.
pub fn since_last_ok(profile_dir: &Path) -> Option<SinceOk> {
    if !profile_dir.join("mods").is_dir() {
        return None;
    }
    let list = load(profile_dir);
    let ok = list.iter().rev().find(|s| s.ok > 0)?;
    Some(SinceOk { since: ok.last, changes: diff(&ok.mods, &scan(profile_dir)) })
}

/// History, newest first, each with its changes against the entry before it.
pub fn history(profile_dir: &Path) -> Vec<HistoryItem> {
    let list = load(profile_dir);
    let mut out: Vec<HistoryItem> = list
        .iter()
        .enumerate()
        .map(|(i, s)| HistoryItem {
            first: s.first,
            last: s.last,
            launches: s.launches,
            ok: s.ok,
            crashes: s.crashes,
            last_result: s.last_result.clone(),
            count: s.mods.len(),
            changes: if i == 0 { Changes::default() } else { diff(&list[i - 1].mods, &s.mods) },
        })
        .collect();
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, v: &str) -> ModEntry {
        ModEntry { id: id.into(), name: id.into(), version: v.into(), file: format!("{id}.jar") }
    }

    #[test]
    fn diff_finds_added_removed_updated() {
        let c = diff(&[m("a", "1"), m("b", "1"), m("c", "1")], &[m("a", "1"), m("b", "2"), m("d", "1")]);
        assert_eq!(c.added.len(), 1);
        assert_eq!(c.added[0].id, "d");
        assert_eq!(c.removed[0].id, "c");
        assert_eq!(c.updated[0].from, "1");
        assert_eq!(c.updated[0].to, "2");
    }

    #[test]
    fn placeholder_version_uses_file_name() {
        assert_eq!(clean_version("${file.jarVersion}", "jei-1.21-19.5.jar"), "jei-1.21-19.5");
        assert_eq!(clean_version("1.2.3", "x.jar"), "1.2.3");
    }

    #[test]
    fn history_records_ok_and_crash() {
        let dir = std::env::temp_dir().join(format!("viento-modlist-{}", now()));
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        record_launch(&dir);
        record_exit(&dir, 0);
        std::fs::write(dir.join("mods").join("new.jar"), b"not a zip").unwrap();
        record_launch(&dir);
        record_exit(&dir, 1);
        let h = history(&dir);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].last_result, "crash");
        assert_eq!(h[0].changes.added[0].id, "new");
        let s = since_last_ok(&dir).unwrap();
        assert_eq!(s.changes.added.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
