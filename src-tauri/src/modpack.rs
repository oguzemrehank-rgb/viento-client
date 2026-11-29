// Modrinth modpacks (.mrpack): import into a new profile and export a profile.
// Spec: zip with modrinth.index.json + overrides/ (+ client-overrides/).

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use crate::profiles::{ProfileInput, ProfileStore};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use tauri::AppHandle;

#[derive(Deserialize, Serialize)]
pub struct Index {
    #[serde(rename = "formatVersion")]
    pub format_version: u32,
    pub game: String,
    #[serde(rename = "versionId")]
    pub version_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub files: Vec<IndexFile>,
    pub dependencies: HashMap<String, String>,
}

#[derive(Deserialize, Serialize)]
pub struct IndexFile {
    pub path: String,
    pub hashes: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<HashMap<String, String>>,
    pub downloads: Vec<String>,
    #[serde(rename = "fileSize")]
    pub file_size: u64,
}

/// Rejects absolute paths and "..": pack files may only land inside the profile.
fn safe_rel(p: &str) -> Option<PathBuf> {
    let path = Path::new(p);
    if path.components().all(|c| matches!(c, Component::Normal(_))) {
        Some(path.to_path_buf())
    } else {
        None
    }
}

/// Download hosts allowed by the .mrpack spec.
fn allowed_host(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .map(|h| {
            ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"]
                .iter()
                .any(|a| h == *a || h.ends_with(&format!(".{a}")))
        })
        .unwrap_or(false)
}

fn loader_of(deps: &HashMap<String, String>) -> AppResult<(String, Option<String>)> {
    for (k, l) in [("fabric-loader", "fabric"), ("quilt-loader", "quilt"), ("neoforge", "neoforge"), ("forge", "forge")] {
        if let Some(v) = deps.get(k) {
            return Ok((l.to_string(), Some(v.clone())));
        }
    }
    Ok(("vanilla".into(), None))
}

/// Creates a new profile from a .mrpack file. Returns the new profile id.
pub async fn import(app: &AppHandle, http: &Client, data_dir: &Path, pack: &Path, color: &str) -> AppResult<String> {
    let bytes = std::fs::read(pack).map_err(|e| AppError::Storage(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| AppError::Other(format!("not a valid .mrpack: {e}")))?;
    let index: Index = {
        let mut f = zip.by_name("modrinth.index.json").map_err(|_| AppError::Other("modrinth.index.json missing".into()))?;
        let mut s = String::new();
        f.read_to_string(&mut s).map_err(|e| AppError::Other(e.to_string()))?;
        serde_json::from_str(&s).map_err(|e| AppError::Other(format!("bad modrinth.index.json: {e}")))?
    };
    if index.game != "minecraft" {
        return Err(AppError::Other("this pack is not for Minecraft".into()));
    }
    let mc = index.dependencies.get("minecraft").cloned().ok_or_else(|| AppError::Other("pack has no minecraft version".into()))?;
    let (loader, loader_version) = loader_of(&index.dependencies)?;

    let mut store = ProfileStore::open(data_dir);
    let profile = store.create(ProfileInput {
        name: index.name.chars().take(64).collect(),
        mc_version: mc,
        loader,
        loader_version,
        ram_mb: None,
        color: color.into(),
    })?;
    let dir = store.dir(&profile.id);

    let result: AppResult<()> = async {
        // 1) Files listed in the index.
        let mut jobs = vec![];
        for f in &index.files {
            if f.env.as_ref().and_then(|e| e.get("client")).map(|c| c == "unsupported").unwrap_or(false) {
                continue;
            }
            let rel = safe_rel(&f.path).ok_or_else(|| AppError::Other(format!("unsafe path in pack: {}", f.path)))?;
            let url = f
                .downloads
                .iter()
                .find(|u| allowed_host(u))
                .ok_or_else(|| AppError::Other(format!("no allowed download for {}", f.path)))?;
            jobs.push(Job { url: url.clone(), path: dir.join(rel), sha1: f.hashes.get("sha1").cloned(), size: Some(f.file_size) });
        }
        download::run(app, http, "modpack", jobs).await?;

        // 2) overrides/ then client-overrides/ (client wins).
        for prefix in ["overrides/", "client-overrides/"] {
            for i in 0..zip.len() {
                let mut e = zip.by_index(i).map_err(|e| AppError::Other(e.to_string()))?;
                let name = e.name().to_string();
                let Some(rest) = name.strip_prefix(prefix) else { continue };
                if rest.is_empty() || e.is_dir() {
                    continue;
                }
                let rel = safe_rel(rest).ok_or_else(|| AppError::Other(format!("unsafe path in pack: {name}")))?;
                let out = dir.join(rel);
                if let Some(p) = out.parent() {
                    std::fs::create_dir_all(p).map_err(|e| AppError::Storage(e.to_string()))?;
                }
                let mut w = std::fs::File::create(&out).map_err(|e| AppError::Storage(e.to_string()))?;
                std::io::copy(&mut e, &mut w).map_err(|e| AppError::Storage(e.to_string()))?;
            }
        }
        Ok(())
    }
    .await;

    if let Err(e) = result {
        // Do not leave a half-installed profile behind.
        let _ = store.delete(&profile.id, true);
        return Err(e);
    }
    download::emit(app, "done", 1, 1);
    Ok(profile.id)
}

/// Downloads a modpack version from Modrinth and imports it.
pub async fn import_from_modrinth(app: &AppHandle, http: &Client, data_dir: &Path, tmp: &Path, project_id: &str) -> AppResult<String> {
    #[derive(Deserialize)]
    struct V {
        files: Vec<F>,
    }
    #[derive(Deserialize)]
    struct F {
        url: String,
        filename: String,
        primary: bool,
        hashes: HashMap<String, String>,
        size: u64,
    }
    let versions: Vec<V> = http
        .get(format!("https://api.modrinth.com/v2/project/{project_id}/version"))
        .query(&[("include_changelog", "false")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let v = versions.into_iter().next().ok_or_else(|| AppError::Other("modpack has no versions".into()))?;
    let f = v
        .files
        .iter()
        .find(|f| f.primary && f.filename.ends_with(".mrpack"))
        .or_else(|| v.files.iter().find(|f| f.filename.ends_with(".mrpack")))
        .ok_or_else(|| AppError::Other("no .mrpack file in this version".into()))?;
    let path = tmp.join(format!("{}.mrpack", crate::profiles::new_id()));
    download::run(app, http, "modpack", vec![Job { url: f.url.clone(), path: path.clone(), sha1: f.hashes.get("sha1").cloned(), size: Some(f.size) }]).await?;
    let r = import(app, http, data_dir, &path, "#7c8cff").await;
    let _ = std::fs::remove_file(&path);
    r
}

/// Exports a profile as .mrpack. Files known to Modrinth are referenced by URL;
/// everything else (and config/) goes into overrides/.
pub async fn export(
    http: &Client,
    profile_dir: &Path,
    name: &str,
    mc: &str,
    loader: &str,
    loader_version: Option<&str>,
    dest: &Path,
) -> AppResult<()> {
    #[derive(Deserialize)]
    struct VF {
        url: String,
        hashes: HashMap<String, String>,
        size: u64,
    }
    #[derive(Deserialize)]
    struct V {
        files: Vec<VF>,
    }

    let mut entries: Vec<(String, PathBuf, String)> = vec![]; // (rel path, abs path, sha1)
    for folder in ["mods", "resourcepacks", "shaderpacks"] {
        let Ok(rd) = std::fs::read_dir(profile_dir.join(folder)) else { continue };
        for e in rd.filter_map(Result::ok) {
            let n = e.file_name().to_string_lossy().into_owned();
            if !e.path().is_file() || n.ends_with(".disabled") {
                continue;
            }
            let data = std::fs::read(e.path()).map_err(|e| AppError::Storage(e.to_string()))?;
            entries.push((format!("{folder}/{n}"), e.path(), download::sha1_hex(&data)));
        }
    }
    let hashes: Vec<&String> = entries.iter().map(|e| &e.2).collect();
    let known: HashMap<String, V> = if hashes.is_empty() {
        HashMap::new()
    } else {
        http.post("https://api.modrinth.com/v2/version_files")
            .json(&json!({ "hashes": hashes, "algorithm": "sha1" }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?
    };

    let mut files = vec![];
    let mut overrides: Vec<(String, PathBuf)> = vec![];
    for (rel, abs, sha1) in entries {
        let hit = known.get(&sha1).and_then(|v| v.files.iter().find(|f| f.hashes.get("sha1") == Some(&sha1)));
        match hit {
            Some(f) => files.push(IndexFile {
                path: rel,
                hashes: f.hashes.clone(),
                env: None,
                downloads: vec![f.url.clone()],
                file_size: f.size,
            }),
            None => overrides.push((rel, abs)),
        }
    }
    // config folder as overrides
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.filter_map(Result::ok) {
                let p = e.path();
                if p.is_dir() {
                    walk(base, &p, out);
                } else if let Ok(rel) = p.strip_prefix(base) {
                    out.push((rel.to_string_lossy().replace('\\', "/"), p));
                }
            }
        }
    }
    walk(profile_dir, &profile_dir.join("config"), &mut overrides);

    let mut deps = HashMap::new();
    deps.insert("minecraft".to_string(), mc.to_string());
    if let Some(lv) = loader_version {
        let key = match loader {
            "fabric" => Some("fabric-loader"),
            "quilt" => Some("quilt-loader"),
            "neoforge" => Some("neoforge"),
            "forge" => Some("forge"),
            _ => None,
        };
        if let Some(k) = key {
            deps.insert(k.to_string(), lv.to_string());
        }
    }
    let index = Index {
        format_version: 1,
        game: "minecraft".into(),
        version_id: "1.0.0".into(),
        name: name.into(),
        summary: Some("Exported with Viento Client".into()),
        files,
        dependencies: deps,
    };

    let out = std::fs::File::create(dest).map_err(|e| AppError::Storage(e.to_string()))?;
    let mut zw = zip::ZipWriter::new(out);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zw.start_file("modrinth.index.json", opts).map_err(|e| AppError::Storage(e.to_string()))?;
    zw.write_all(&serde_json::to_vec_pretty(&index).unwrap()).map_err(|e| AppError::Storage(e.to_string()))?;
    for (rel, abs) in overrides {
        zw.start_file(format!("overrides/{rel}"), opts).map_err(|e| AppError::Storage(e.to_string()))?;
        let data = std::fs::read(abs).map_err(|e| AppError::Storage(e.to_string()))?;
        zw.write_all(&data).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    zw.finish().map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_and_host_checks() {
        assert!(safe_rel("mods/a.jar").is_some());
        assert!(safe_rel("../evil.jar").is_none());
        assert!(safe_rel("C:/Windows/x.dll").is_none());
        assert!(safe_rel("/etc/passwd").is_none());
        assert!(allowed_host("https://cdn.modrinth.com/data/x/y.jar"));
        assert!(allowed_host("https://github.com/a/b/releases/download/x.jar"));
        assert!(!allowed_host("https://evil.example.com/x.jar"));
    }
}
