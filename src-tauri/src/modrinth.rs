// Modrinth API v2 (no key needed). Search, install with dependencies,
// list installed files by hash, enable/disable, remove and update.

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

const API: &str = "https://api.modrinth.com/v2";

// ------------------------------------------------------------ types

#[derive(Serialize, Deserialize, Clone)]
pub struct SearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub project_type: String,
    #[serde(default)]
    pub display_categories: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub total_hits: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct VFile {
    pub hashes: HashMap<String, String>,
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Dependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    pub version_type: String,
    pub files: Vec<VFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Project {
    id: String,
    title: String,
    icon_url: Option<String>,
    slug: String,
}

/// A file inside a profile folder, matched to Modrinth when possible.
#[derive(Serialize, Clone)]
pub struct InstalledFile {
    pub file_name: String,
    pub enabled: bool,
    pub kind: String,
    pub sha1: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub title: Option<String>,
    pub version_number: Option<String>,
    pub icon_url: Option<String>,
    pub slug: Option<String>,
    pub update: Option<UpdateInfo>,
}

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    pub version_id: String,
    pub version_number: String,
}

// ------------------------------------------------------------ helpers

/// Folder inside the profile for each project type.
pub fn folder_for(kind: &str) -> &'static str {
    match kind {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        "datapack" => "datapacks",
        _ => "mods",
    }
}

/// Loaders whose mods a profile can use. Quilt also runs most Fabric mods.
/// "host+guest" (experimental bridge, see bridge.rs) allows both.
fn compatible_loaders(loader: &str) -> Vec<&'static str> {
    if let Some((host, guest)) = loader.split_once('+') {
        let mut v = compatible_loaders(host);
        v.extend(compatible_loaders(guest));
        return v;
    }
    match loader {
        "fabric" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "neoforge" => vec!["neoforge"],
        "forge" => vec!["forge"],
        _ => vec![],
    }
}

fn check(r: reqwest::Response) -> AppResult<reqwest::Response> {
    if r.status().as_u16() == 429 {
        return Err(AppError::Network("Modrinth rate limit reached, try again in a minute".into()));
    }
    Ok(r.error_for_status()?)
}

// ------------------------------------------------------------ search

pub async fn search(
    http: &Client,
    query: &str,
    kind: &str,
    mc: &str,
    loader: &str,
    index: &str,
    offset: u32,
) -> AppResult<SearchResult> {
    let mut facets: Vec<Vec<String>> = vec![vec![format!("project_type:{kind}")], vec![format!("versions:{mc}")]];
    if kind == "mod" {
        let ls = compatible_loaders(loader);
        if !ls.is_empty() {
            facets.push(ls.iter().map(|l| format!("categories:{l}")).collect());
        }
    }
    let facets = serde_json::to_string(&facets).unwrap_or_default();
    let r = http
        .get(format!("{API}/search"))
        .query(&[
            ("query", query),
            ("facets", facets.as_str()),
            ("index", index),
            ("offset", &offset.to_string()),
            ("limit", "20"),
        ])
        .send()
        .await?;
    Ok(check(r)?.json().await?)
}

/// Modpack search (not tied to a profile: a modpack creates its own).
pub async fn search_modpacks(http: &Client, query: &str, index: &str, offset: u32) -> AppResult<SearchResult> {
    let facets = serde_json::to_string(&vec![vec!["project_type:modpack"]]).unwrap_or_default();
    let r = http
        .get(format!("{API}/search"))
        .query(&[("query", query), ("facets", facets.as_str()), ("index", index), ("offset", &offset.to_string()), ("limit", "20")])
        .send()
        .await?;
    Ok(check(r)?.json().await?)
}

/// Versions of a project usable in this profile, newest first.
pub async fn compatible_versions(http: &Client, project: &str, kind: &str, mc: &str, loader: &str) -> AppResult<Vec<Version>> {
    // Bridged profile: a native build for the host loader always wins over a bridged one.
    if kind == "mod" {
        if let Some((host, _)) = loader.split_once('+') {
            let native = Box::pin(compatible_versions(http, project, kind, mc, host)).await?;
            if !native.is_empty() {
                return Ok(native);
            }
        }
    }
    let mut q: Vec<(&str, String)> = vec![
        ("game_versions", serde_json::to_string(&[mc]).unwrap()),
        ("include_changelog", "false".into()),
    ];
    if kind == "mod" {
        q.push(("loaders", serde_json::to_string(&compatible_loaders(loader)).unwrap()));
    } else if kind == "datapack" {
        q.push(("loaders", "[\"datapack\"]".into()));
    }
    let r = http.get(format!("{API}/project/{project}/version")).query(&q).send().await?;
    Ok(check(r)?.json().await?)
}

async fn get_version(http: &Client, id: &str) -> AppResult<Version> {
    let r = http.get(format!("{API}/version/{id}")).send().await?;
    Ok(check(r)?.json().await?)
}

fn primary_file(v: &Version) -> AppResult<&VFile> {
    v.files
        .iter()
        .find(|f| f.primary)
        .or_else(|| v.files.first())
        .ok_or_else(|| AppError::Other(format!("version {} has no files", v.id)))
}

fn job_for(file: &VFile, dir: &Path) -> Job {
    Job {
        url: file.url.clone(),
        path: dir.join(&file.filename),
        sha1: file.hashes.get("sha1").cloned(),
        size: Some(file.size),
    }
}

// ------------------------------------------------------------ install

/// Installs a project (a specific version, or the newest compatible one) and its
/// required dependencies. Projects already present in the profile are skipped.
pub async fn install(
    app: &AppHandle,
    http: &Client,
    profile_dir: &Path,
    kind: &str,
    mc: &str,
    loader: &str,
    project_id: &str,
    version_id: Option<&str>,
) -> AppResult<Vec<String>> {
    let installed: HashSet<String> = list_installed(http, profile_dir, mc, loader, false)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.project_id)
        .collect();

    // On NeoForge/Forge + Connector, Fabric API itself is replaced by Forgified Fabric API.
    let (project_id, version_id) = if loader.ends_with("+fabric") && (project_id == "P7dR8mSH" || project_id == "fabric-api") {
        ("Aqlf1Shp", None)
    } else {
        (project_id, version_id)
    };
    let mut queue: Vec<(String, Option<String>)> = vec![(project_id.to_string(), version_id.map(String::from))];
    let mut seen: HashSet<String> = HashSet::new();
    let mut jobs = vec![];
    let mut names = vec![];

    while let Some((pid, vid)) = queue.pop() {
        if !seen.insert(pid.clone()) {
            continue;
        }
        let is_root = pid == project_id;
        if !is_root && installed.contains(&pid) {
            continue; // dependency already there
        }
        let v = match vid {
            Some(id) => get_version(http, &id).await?,
            None => compatible_versions(http, &pid, kind, mc, loader)
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| AppError::Other(format!("no compatible version of {pid} for {mc} / {loader}")))?,
        };
        let file = primary_file(&v)?;
        let dir = profile_dir.join(folder_for(kind));
        jobs.push(job_for(file, &dir));
        names.push(file.filename.clone());
        if kind == "mod" {
            for d in v.dependencies.iter().filter(|d| d.dependency_type == "required") {
                // On NeoForge/Forge + Connector, Fabric API is replaced by Forgified Fabric API.
                if loader.ends_with("+fabric") && d.project_id.as_deref() == Some("P7dR8mSH") {
                    queue.push(("Aqlf1Shp".to_string(), None));
                    continue;
                }
                if let Some(dp) = &d.project_id {
                    queue.push((dp.clone(), d.version_id.clone()));
                } else if let Some(dv) = &d.version_id {
                    let dv = get_version(http, dv).await?;
                    queue.push((dv.project_id.clone(), Some(dv.id.clone())));
                }
            }
        }
    }
    download::run(app, http, "mods", jobs).await?;
    download::emit(app, "done", 1, 1);
    Ok(names)
}

// ------------------------------------------------------------ installed files

fn sha1_file(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|d| download::sha1_hex(&d))
}

fn scan(profile_dir: &Path) -> Vec<(String, PathBuf, bool, String)> {
    let mut out = vec![];
    for kind in ["mod", "resourcepack", "shader", "datapack"] {
        let dir = profile_dir.join(folder_for(kind));
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            let ok_ext = if kind == "mod" {
                lower.ends_with(".jar") || lower.ends_with(".jar.disabled")
            } else {
                lower.ends_with(".zip") || lower.ends_with(".zip.disabled")
            };
            if !ok_ext || !e.path().is_file() {
                continue;
            }
            out.push((name.clone(), e.path(), !lower.ends_with(".disabled"), kind.to_string()));
        }
    }
    out
}

/// Lists mods/resource packs/shaders in the profile and matches them on Modrinth by SHA1.
pub async fn list_installed(
    http: &Client,
    profile_dir: &Path,
    mc: &str,
    loader: &str,
    with_updates: bool,
) -> AppResult<Vec<InstalledFile>> {
    let files = scan(profile_dir);
    let hashed: Vec<(String, PathBuf, bool, String, String)> = tokio::task::spawn_blocking(move || {
        files
            .into_iter()
            .filter_map(|(n, p, en, k)| sha1_file(&p).map(|h| (n, p, en, k, h)))
            .collect()
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?;

    let hashes: Vec<String> = hashed.iter().map(|x| x.4.clone()).collect();
    let mut by_hash: HashMap<String, Version> = HashMap::new();
    let mut projects: HashMap<String, Project> = HashMap::new();
    let mut updates: HashMap<String, Version> = HashMap::new();

    if !hashes.is_empty() {
        if let Ok(r) = http
            .post(format!("{API}/version_files"))
            .json(&json!({ "hashes": hashes, "algorithm": "sha1" }))
            .send()
            .await
        {
            if let Ok(r) = check(r) {
                by_hash = r.json().await.unwrap_or_default();
            }
        }
        let ids: Vec<String> = by_hash.values().map(|v| v.project_id.clone()).collect::<HashSet<_>>().into_iter().collect();
        if !ids.is_empty() {
            let r = http
                .get(format!("{API}/projects"))
                .query(&[("ids", serde_json::to_string(&ids).unwrap())])
                .send()
                .await;
            if let Ok(Ok(r)) = r.map(check) {
                let list: Vec<Project> = r.json().await.unwrap_or_default();
                projects = list.into_iter().map(|p| (p.id.clone(), p)).collect();
            }
        }
        if with_updates {
            let mod_hashes: Vec<String> = hashed.iter().filter(|x| x.3 == "mod").map(|x| x.4.clone()).collect();
            let loaders = compatible_loaders(loader);
            if !mod_hashes.is_empty() && !loaders.is_empty() {
                if let Ok(r) = http
                    .post(format!("{API}/version_files/update"))
                    .json(&json!({ "hashes": mod_hashes, "algorithm": "sha1", "loaders": loaders, "game_versions": [mc] }))
                    .send()
                    .await
                {
                    if let Ok(r) = check(r) {
                        updates = r.json().await.unwrap_or_default();
                    }
                }
            }
        }
    }

    let mut out: Vec<InstalledFile> = hashed
        .into_iter()
        .map(|(name, _, enabled, kind, sha1)| {
            let v = by_hash.get(&sha1);
            let p = v.and_then(|v| projects.get(&v.project_id));
            let update = match (v, updates.get(&sha1)) {
                (Some(cur), Some(new)) if new.id != cur.id => {
                    Some(UpdateInfo { version_id: new.id.clone(), version_number: new.version_number.clone() })
                }
                _ => None,
            };
            InstalledFile {
                file_name: name,
                enabled,
                kind,
                sha1,
                project_id: v.map(|v| v.project_id.clone()),
                version_id: v.map(|v| v.id.clone()),
                title: p.map(|p| p.title.clone()),
                version_number: v.map(|v| v.version_number.clone()),
                icon_url: p.and_then(|p| p.icon_url.clone()),
                slug: p.map(|p| p.slug.clone()),
                update,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        a.title
            .clone()
            .unwrap_or_else(|| a.file_name.clone())
            .to_lowercase()
            .cmp(&b.title.clone().unwrap_or_else(|| b.file_name.clone()).to_lowercase())
    });
    Ok(out)
}

/// Only plain file names inside the profile's content folders are accepted.
pub fn resolve_file(profile_dir: &Path, kind: &str, file_name: &str) -> AppResult<PathBuf> {
    if file_name.contains(['/', '\\']) || file_name.contains("..") {
        return Err(AppError::Other("invalid file name".into()));
    }
    let p = profile_dir.join(folder_for(kind)).join(file_name);
    if !p.is_file() {
        return Err(AppError::Other(format!("{file_name} not found")));
    }
    Ok(p)
}

pub fn set_enabled(profile_dir: &Path, kind: &str, file_name: &str, enabled: bool) -> AppResult<()> {
    let p = resolve_file(profile_dir, kind, file_name)?;
    let name = p.file_name().unwrap().to_string_lossy().into_owned();
    let target = if enabled {
        name.strip_suffix(".disabled").map(String::from)
    } else if !name.ends_with(".disabled") {
        Some(format!("{name}.disabled"))
    } else {
        None
    };
    if let Some(t) = target {
        std::fs::rename(&p, p.with_file_name(t)).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    Ok(())
}

pub fn remove(profile_dir: &Path, kind: &str, file_name: &str) -> AppResult<()> {
    let p = resolve_file(profile_dir, kind, file_name)?;
    std::fs::remove_file(p).map_err(|e| AppError::Storage(e.to_string()))
}

/// Replaces an installed file with another version of the same project.
pub async fn update_file(
    app: &AppHandle,
    http: &Client,
    profile_dir: &Path,
    kind: &str,
    file_name: &str,
    new_version_id: &str,
) -> AppResult<String> {
    let old = resolve_file(profile_dir, kind, file_name)?;
    let was_enabled = !file_name.ends_with(".disabled");
    let v = get_version(http, new_version_id).await?;
    let f = primary_file(&v)?.clone();
    let dir = profile_dir.join(folder_for(kind));
    download::run(app, http, "mods", vec![job_for(&f, &dir)]).await?;
    if old.file_name().map(|n| n.to_string_lossy() != f.filename).unwrap_or(true) {
        std::fs::remove_file(&old).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    if !was_enabled {
        set_enabled(profile_dir, kind, &f.filename, false)?;
    }
    download::emit(app, "done", 1, 1);
    Ok(f.filename)
}

// ------------------------------------------------------------ install plan (preview before installing)

#[derive(Serialize, Clone)]
pub struct PlanItem {
    pub project_id: String,
    pub title: String,
    /// Already in the profile (nothing to download).
    pub installed: bool,
}

#[derive(Serialize, Clone)]
pub struct PlanConflict {
    pub project_id: String,
    pub title: String,
    pub file_name: Option<String>,
    /// "new_says" = the mod being added lists it as incompatible; "installed_says" = an installed mod lists the new one.
    pub reason: String,
}

#[derive(Serialize, Clone)]
pub struct InstallPlan {
    pub compatible: bool,
    pub already_installed: bool,
    pub version_id: Option<String>,
    pub version_number: Option<String>,
    /// Required mods that will be installed too (or are already there).
    pub required: Vec<PlanItem>,
    pub optional: Vec<PlanItem>,
    pub conflicts: Vec<PlanConflict>,
}

async fn get_versions(http: &Client, ids: &[String]) -> Vec<Version> {
    if ids.is_empty() {
        return vec![];
    }
    let Ok(r) = http.get(format!("{API}/versions")).query(&[("ids", serde_json::to_string(ids).unwrap())]).send().await else {
        return vec![];
    };
    match check(r) {
        Ok(r) => r.json().await.unwrap_or_default(),
        Err(_) => vec![],
    }
}

async fn project_titles(http: &Client, ids: &[String]) -> HashMap<String, String> {
    if ids.is_empty() {
        return HashMap::new();
    }
    let r = http.get(format!("{API}/projects")).query(&[("ids", serde_json::to_string(ids).unwrap())]).send().await;
    match r.map(check) {
        Ok(Ok(r)) => {
            let list: Vec<Project> = r.json().await.unwrap_or_default();
            list.into_iter().map(|p| (p.id, p.title)).collect()
        }
        _ => HashMap::new(),
    }
}

/// What installing `project` into one profile would do: chosen version, required mods
/// (installed automatically), optional ones and conflicts with mods already in the profile.
pub async fn plan(http: &Client, profile_dir: &Path, kind: &str, mc: &str, loader: &str, project: &str) -> AppResult<InstallPlan> {
    let mut out = InstallPlan {
        compatible: false,
        already_installed: false,
        version_id: None,
        version_number: None,
        required: vec![],
        optional: vec![],
        conflicts: vec![],
    };
    if kind == "mod" && (loader == "vanilla" || loader.is_empty()) {
        return Ok(out);
    }
    let Some(v) = compatible_versions(http, project, kind, mc, loader).await?.into_iter().next() else {
        return Ok(out);
    };
    let root_pid = v.project_id.clone();
    out.compatible = true;
    out.version_id = Some(v.id.clone());
    out.version_number = Some(v.version_number.clone());

    let installed = list_installed(http, profile_dir, mc, loader, false).await.unwrap_or_default();
    let by_pid: HashMap<String, &InstalledFile> = installed.iter().filter_map(|f| f.project_id.clone().map(|p| (p, f))).collect();
    out.already_installed = by_pid.contains_key(&root_pid);
    if kind != "mod" {
        return Ok(out);
    }

    // Walk required dependencies (like install() does), without downloading.
    let mut required: Vec<String> = vec![];
    let mut optional: Vec<String> = vec![];
    let mut incompatible: Vec<String> = vec![];
    let mut queue: Vec<Version> = vec![v];
    let mut seen: HashSet<String> = HashSet::from([root_pid.clone()]);
    let mut depth = 0;
    while let Some(ver) = queue.pop() {
        depth += 1;
        if depth > 40 {
            break;
        }
        for d in &ver.dependencies {
            let pid = match (&d.project_id, &d.version_id) {
                (Some(p), _) => p.clone(),
                (None, Some(vid)) => match get_version(http, vid).await {
                    Ok(dv) => dv.project_id,
                    Err(_) => continue,
                },
                _ => continue,
            };
            match d.dependency_type.as_str() {
                "required" => {
                    if seen.insert(pid.clone()) {
                        required.push(pid.clone());
                        if !by_pid.contains_key(&pid) {
                            if let Ok(Some(dv)) = compatible_versions(http, &pid, kind, mc, loader).await.map(|l| l.into_iter().next()) {
                                queue.push(dv);
                            }
                        }
                    }
                }
                "optional" if ver.project_id == root_pid => {
                    if !optional.contains(&pid) && !seen.contains(&pid) {
                        optional.push(pid);
                    }
                }
                "incompatible" => incompatible.push(pid),
                _ => {}
            }
        }
    }

    // Installed mods that say they do not work with the new one (or with one of its requirements).
    let new_ids: HashSet<String> = std::iter::once(root_pid.clone()).chain(required.iter().cloned()).collect();
    let inst_vids: Vec<String> = installed.iter().filter(|f| f.enabled).filter_map(|f| f.version_id.clone()).collect();
    let mut reverse: Vec<(String, String)> = vec![]; // (installed pid, reason)
    for chunk in inst_vids.chunks(100) {
        for iv in get_versions(http, chunk).await {
            if iv.dependencies.iter().any(|d| d.dependency_type == "incompatible" && d.project_id.as_ref().is_some_and(|p| new_ids.contains(p))) {
                reverse.push((iv.project_id.clone(), "installed_says".into()));
            }
        }
    }

    let mut ids: Vec<String> = required.iter().chain(optional.iter()).chain(incompatible.iter()).cloned().collect();
    ids.extend(reverse.iter().map(|r| r.0.clone()));
    ids.sort();
    ids.dedup();
    let titles = project_titles(http, &ids).await;
    let title = |pid: &str| -> String {
        titles
            .get(pid)
            .cloned()
            .or_else(|| by_pid.get(pid).and_then(|f| f.title.clone()))
            .unwrap_or_else(|| pid.to_string())
    };
    out.required = required.iter().map(|p| PlanItem { project_id: p.clone(), title: title(p), installed: by_pid.contains_key(p) }).collect();
    out.optional = optional.iter().map(|p| PlanItem { project_id: p.clone(), title: title(p), installed: by_pid.contains_key(p) }).collect();
    for p in incompatible.iter().filter(|p| by_pid.get(p.as_str()).is_some_and(|f| f.enabled)) {
        out.conflicts.push(PlanConflict {
            project_id: p.clone(),
            title: title(p),
            file_name: by_pid.get(p.as_str()).map(|f| f.file_name.clone()),
            reason: "new_says".into(),
        });
    }
    for (p, reason) in reverse {
        if out.conflicts.iter().any(|c| c.project_id == p) {
            continue;
        }
        out.conflicts.push(PlanConflict {
            project_id: p.clone(),
            title: title(&p),
            file_name: by_pid.get(p.as_str()).map(|f| f.file_name.clone()),
            reason,
        });
    }
    Ok(out)
}

// ------------------------------------------------------------ transfer between profiles

#[derive(Serialize, Clone)]
pub struct TransferItem {
    pub file_name: String,
    pub kind: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub project_id: Option<String>,
    /// Version to install in the target profile.
    pub version_id: Option<String>,
    pub version_number: Option<String>,
    /// "ok" (compatible version found) | "already" (target has it) | "copy" (not on Modrinth, same game
    /// version and loader: the file is copied) | "none" (no version for the target) | "unknown" (not on Modrinth, different target)
    pub status: String,
}

/// Which mods/packs of `from` can go to the target profile (one Modrinth request for all of them).
pub async fn transfer_preview(
    http: &Client,
    from_dir: &Path,
    from_mc: &str,
    from_loader: &str,
    to_dir: &Path,
    to_mc: &str,
    to_loader: &str,
) -> AppResult<Vec<TransferItem>> {
    let src = list_installed(http, from_dir, from_mc, from_loader, false).await?;
    let dst = list_installed(http, to_dir, to_mc, to_loader, false).await.unwrap_or_default();
    let dst_pids: HashSet<String> = dst.iter().filter_map(|f| f.project_id.clone()).collect();
    let dst_names: HashSet<String> = dst.iter().map(|f| f.file_name.trim_end_matches(".disabled").to_string()).collect();
    let same_target = from_mc == to_mc && compatible_loaders(from_loader) == compatible_loaders(to_loader);

    // Latest version of every source file for the target game version, per kind.
    let mut latest: HashMap<String, Version> = HashMap::new();
    for kind in ["mod", "resourcepack", "shader"] {
        let hashes: Vec<String> = src.iter().filter(|f| f.kind == kind && f.project_id.is_some()).map(|f| f.sha1.clone()).collect();
        if hashes.is_empty() {
            continue;
        }
        let mut body = json!({ "hashes": hashes, "algorithm": "sha1", "game_versions": [to_mc] });
        if kind == "mod" {
            let ls = compatible_loaders(to_loader);
            if ls.is_empty() {
                continue; // vanilla target: no mods
            }
            body["loaders"] = json!(ls);
        }
        if let Ok(r) = http.post(format!("{API}/version_files/update")).json(&body).send().await {
            if let Ok(r) = check(r) {
                let m: HashMap<String, Version> = r.json().await.unwrap_or_default();
                latest.extend(m);
            }
        }
    }

    let mut out = vec![];
    for f in src.into_iter().filter(|f| f.kind != "datapack") {
        let title = f.title.clone().unwrap_or_else(|| f.file_name.trim_end_matches(".disabled").to_string());
        let base = f.file_name.trim_end_matches(".disabled").to_string();
        let mut item = TransferItem {
            file_name: f.file_name.clone(),
            kind: f.kind.clone(),
            title,
            icon_url: f.icon_url.clone(),
            project_id: f.project_id.clone(),
            version_id: None,
            version_number: None,
            status: "none".into(),
        };
        if f.project_id.as_ref().is_some_and(|p| dst_pids.contains(p)) || dst_names.contains(&base) {
            item.status = "already".into();
        } else if f.project_id.is_none() {
            let vanilla_mod = f.kind == "mod" && compatible_loaders(to_loader).is_empty();
            item.status = if same_target && !vanilla_mod { "copy".into() } else { "unknown".into() };
        } else if let Some(v) = latest.get(&f.sha1) {
            // The update route may answer with a version for another game version; double-check.
            if v.game_versions.iter().any(|g| g == to_mc) {
                item.version_id = Some(v.id.clone());
                item.version_number = Some(v.version_number.clone());
                item.status = "ok".into();
            }
        }
        out.push(item);
    }
    out.sort_by_key(|i| match i.status.as_str() {
        "ok" => 0,
        "copy" => 1,
        "already" => 3,
        _ => 2,
    });
    Ok(out)
}
