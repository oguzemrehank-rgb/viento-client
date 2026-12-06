// Viento Client - Rust backend entry point.

mod accounts;
mod auth;
mod bridge;
mod crash;
mod curseforge;
mod download;
mod dpapi;
mod error;
mod extras;
mod hardware;
mod forge;
mod hud;
mod importer;
mod invite;
mod launch;
mod loaders;
mod modlist;
mod modpack;
mod modrinth;
mod mojang;
mod news;
mod perf;
mod rpc;
mod servers;
mod share;
mod skins;
mod profiles;
mod settings;
mod shaders;
mod vaccount;
mod worlds;

use accounts::{AccountView, Store};
use error::{AppError, AppResult};
use settings::Settings;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{Manager, State};
use tokio::sync::Mutex;

/// Minecraft session kept in memory only (never written to disk).
struct Session {
    access_token: String,
    expires_at: Instant,
}

struct AppState {
    http: reqwest::Client,
    accounts_path: PathBuf,
    settings_path: PathBuf,
    app_data: PathBuf,
    store: Mutex<Store>,
    settings: Mutex<Settings>,
    sessions: Mutex<HashMap<String, Session>>,
    login_running: Mutex<bool>,
    install_running: Mutex<bool>,
    profiles_lock: Mutex<()>,
    /// Present only when a CurseForge API key was provided at build time.
    cf_http: Option<reqwest::Client>,
}

impl AppState {
    async fn layout(&self) -> mojang::Layout {
        let s = self.settings.lock().await;
        mojang::Layout { root: settings::resolve_data_dir(&s, &self.app_data) }
    }
}

#[derive(serde::Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    developer: &'static str,
    contact: &'static str,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "Viento Client",
        version: env!("CARGO_PKG_VERSION"),
        developer: "Yokedicibler",
        contact: "vientoclient@gmail.com",
    }
}

// ------------------------------------------------------------ accounts

#[tauri::command]
async fn list_accounts(state: State<'_, AppState>) -> AppResult<Vec<AccountView>> {
    Ok(state.store.lock().await.views())
}

async fn remember_session(state: &AppState, mc: &auth::McSession, refresh_token: &str) -> AppResult<AccountView> {
    let mut store = state.store.lock().await;
    store.upsert(&mc.uuid, &mc.name, mc.skin_url.clone(), refresh_token)?;
    accounts::save(&state.accounts_path, &store)?;
    state.sessions.lock().await.insert(
        mc.uuid.clone(),
        Session {
            access_token: mc.access_token.clone(),
            expires_at: Instant::now() + Duration::from_secs(mc.expires_in.saturating_sub(60)),
        },
    );
    Ok(store.views().into_iter().find(|v| v.uuid == mc.uuid).unwrap())
}

/// Full interactive sign-in. Adds (or updates) the account and makes it active.
#[tauri::command]
async fn login_microsoft(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<AccountView> {
    {
        let mut running = state.login_running.lock().await;
        if *running {
            return Err(AppError::Other("a sign-in is already in progress".into()));
        }
        *running = true;
    }
    let result = async {
        let ms = auth::interactive_login(&app, &state.http).await?;
        let mc = auth::minecraft_login(&app, &state.http, &ms.access_token).await?;
        remember_session(&state, &mc, &ms.refresh_token).await
    }
    .await;
    *state.login_running.lock().await = false;
    result
}

/// Silent re-validation with the stored refresh token (no browser).
#[tauri::command]
async fn refresh_account(app: tauri::AppHandle, state: State<'_, AppState>, uuid: String) -> AppResult<AccountView> {
    let rt = state.store.lock().await.refresh_token(&uuid)?;
    let ms = auth::refresh(&state.http, &rt).await?;
    let mc = auth::minecraft_login(&app, &state.http, &ms.access_token).await?;
    remember_session(&state, &mc, &ms.refresh_token).await
}

#[tauri::command]
async fn remove_account(state: State<'_, AppState>, uuid: String) -> AppResult<Vec<AccountView>> {
    let mut store = state.store.lock().await;
    store.remove(&uuid);
    accounts::save(&state.accounts_path, &store)?;
    state.sessions.lock().await.remove(&uuid);
    Ok(store.views())
}

#[tauri::command]
async fn set_active_account(state: State<'_, AppState>, uuid: String) -> AppResult<Vec<AccountView>> {
    let mut store = state.store.lock().await;
    store.set_active(&uuid)?;
    accounts::save(&state.accounts_path, &store)?;
    Ok(store.views())
}

// ------------------------------------------------------------ settings

#[derive(serde::Serialize)]
struct SettingsView {
    settings: Settings,
    data_dir: String,
    data_dir_ascii: bool,
}

async fn settings_view(state: &AppState) -> SettingsView {
    let s = state.settings.lock().await.clone();
    let dir = settings::resolve_data_dir(&s, &state.app_data);
    SettingsView { data_dir_ascii: settings::is_ascii_path(&dir), data_dir: dir.to_string_lossy().into_owned(), settings: s }
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> AppResult<SettingsView> {
    Ok(settings_view(&state).await)
}

#[tauri::command]
async fn save_settings(state: State<'_, AppState>, settings: Settings) -> AppResult<SettingsView> {
    settings::save(&state.settings_path, &settings)?;
    download::set_limit_kbps(settings.download_limit_kbps);
    rpc::send(rpc::Msg::Enabled(settings.discord_rpc));
    *state.settings.lock().await = settings;
    Ok(settings_view(&state).await)
}

// ------------------------------------------------------------ versions / install / launch

/// Oldest version Viento offers at all (1.7 and older use a legacy asset layout).
const OLDEST_VERSION: &str = "1.8";
/// Mod loaders are only offered from this version on; older ones are vanilla only.
const OLDEST_MODDED: &str = "1.12";

#[derive(serde::Serialize)]
struct VersionEntry {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    mods_allowed: bool,
    /// Exception: Forge only (e.g. 1.8.9 for PvP players).
    forge_only: bool,
}

/// Manifest list (newest first) restricted to 1.8+, with the "mods allowed" flag (1.12+).
async fn supported_versions(http: &reqwest::Client) -> AppResult<Vec<VersionEntry>> {
    let all = mojang::version_list(http).await?;
    let pos = |id: &str| all.iter().position(|v| v.id == id).unwrap_or(usize::MAX);
    let (oldest, modded) = (pos(OLDEST_VERSION), pos(OLDEST_MODDED));
    Ok(all
        .iter()
        .enumerate()
        .filter(|(i, _)| *i <= oldest)
        .map(|(i, v)| VersionEntry {
            id: v.id.clone(),
            kind: v.kind.clone(),
            mods_allowed: i <= modded,
            forge_only: i > modded && forge::LEGACY_FORGE.contains(&v.id.as_str()),
        })
        .collect())
}

#[tauri::command]
async fn list_versions(state: State<'_, AppState>, include_snapshots: bool) -> AppResult<Vec<VersionEntry>> {
    Ok(supported_versions(&state.http)
        .await?
        .into_iter()
        .filter(|v| v.kind == "release" || (include_snapshots && v.kind == "snapshot"))
        .collect())
}

/// Enforces the version policy for a profile (1.8+, loaders 1.12+).
async fn check_version_policy(http: &reqwest::Client, mc: &str, loader: &str) -> AppResult<()> {
    let list = supported_versions(http).await?;
    let v = list
        .iter()
        .find(|v| v.id == mc)
        .ok_or_else(|| AppError::Other(format!("Minecraft {mc} is not supported (oldest: {OLDEST_VERSION})")))?;
    if loader != "vanilla" && !v.mods_allowed && !(v.forge_only && loader == "forge") {
        return Err(AppError::Other(format!("mod loaders are available from {OLDEST_MODDED}; {mc} runs as vanilla")));
    }
    Ok(())
}

#[tauri::command]
async fn scan_launchers() -> AppResult<Vec<importer::Found>> {
    tokio::task::spawn_blocking(importer::scan).await.map_err(|e| AppError::Other(e.to_string()))
}

#[derive(serde::Serialize)]
struct ImportResult {
    id: String,
    /// "vanilla" when the loader had to be dropped by the version policy.
    downgraded: bool,
}

#[tauri::command]
async fn import_found(state: State<'_, AppState>, found: importer::Found) -> AppResult<ImportResult> {
    let list = supported_versions(&state.http).await?;
    let v = list
        .iter()
        .find(|v| v.id == found.mc)
        .ok_or_else(|| AppError::Other(format!("Minecraft {} is not supported (oldest: {OLDEST_VERSION})", found.mc)))?;
    let loader_ok = found.loader == "vanilla" || v.mods_allowed || (v.forge_only && found.loader == "forge");
    let (loader, lv) = if loader_ok { (found.loader.clone(), found.loader_version.clone()) } else { ("vanilla".to_string(), None) };
    let root = state.layout().await.root;
    let _g = state.profiles_lock.lock().await;
    let f = found.clone();
    let id = tokio::task::spawn_blocking(move || importer::import(&root, &f, &loader, lv))
        .await
        .map_err(|e| AppError::Other(e.to_string()))??;
    Ok(ImportResult { id, downgraded: !loader_ok })
}

#[tauri::command]
async fn create_share_code(state: State<'_, AppState>, profile_id: String) -> AppResult<share::ShareResult> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    share::create(&state.http, &dir, &p.name, &p.mc_version, &p.loader, p.loader_version.as_deref()).await
}

#[tauri::command]
async fn import_share_code(app: tauri::AppHandle, state: State<'_, AppState>, code: String) -> AppResult<String> {
    let layout = state.layout().await;
    let _g = state.profiles_lock.lock().await;
    share::import(&app, &state.http, &layout.root, &code).await
}

async fn do_install(app: &tauri::AppHandle, state: &AppState, version: &str) -> AppResult<mojang::Installed> {
    {
        let mut running = state.install_running.lock().await;
        if *running {
            return Err(AppError::Other("an install is already running".into()));
        }
        *running = true;
    }
    let layout = state.layout().await;
    let r = mojang::install_version(app, &state.http, &layout, version).await;
    *state.install_running.lock().await = false;
    r
}

// ------------------------------------------------------------ profiles

impl AppState {
    async fn profiles(&self) -> profiles::ProfileStore {
        let layout = self.layout().await;
        profiles::ProfileStore::open(&layout.root)
    }
}

#[tauri::command]
async fn list_profiles(state: State<'_, AppState>) -> AppResult<Vec<profiles::ProfileView>> {
    let _g = state.profiles_lock.lock().await;
    let mut store = state.profiles().await;
    if store.list.is_empty() && !store.path.exists() {
        // First run: one vanilla profile on the latest release.
        if let Ok(list) = mojang::version_list(&state.http).await {
            if let Some(latest) = list.iter().find(|v| v.kind == "release") {
                store.create(profiles::ProfileInput {
                    name: "Vanilla".into(),
                    mc_version: latest.id.clone(),
                    loader: "vanilla".into(),
                    loader_version: None,
                    ram_mb: None,
                    color: "#3ddc97".into(),
                })?;
            }
        }
    }
    Ok(store.views())
}

#[tauri::command]
async fn create_profile(state: State<'_, AppState>, input: profiles::ProfileInput) -> AppResult<profiles::Profile> {
    let _g = state.profiles_lock.lock().await;
    state.profiles().await.create(input)
}

#[tauri::command]
async fn update_profile(state: State<'_, AppState>, id: String, input: profiles::ProfileInput) -> AppResult<profiles::Profile> {
    let _g = state.profiles_lock.lock().await;
    state.profiles().await.update(&id, input)
}

#[tauri::command]
async fn delete_profile(state: State<'_, AppState>, id: String, delete_files: bool) -> AppResult<()> {
    let _g = state.profiles_lock.lock().await;
    state.profiles().await.delete(&id, delete_files)
}

#[tauri::command]
async fn duplicate_profile(state: State<'_, AppState>, id: String, name: String) -> AppResult<profiles::Profile> {
    let _g = state.profiles_lock.lock().await;
    state.profiles().await.duplicate(&id, &name)
}

#[tauri::command]
async fn open_profile_folder(app: tauri::AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let store = state.profiles().await;
    store.get(&id)?;
    let dir = store.dir(&id);
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Storage(e.to_string()))?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Other(e.to_string()))
}

/// Installs everything a profile needs (game version + mod loader).
async fn install_profile_inner(app: &tauri::AppHandle, state: &AppState, p: &profiles::Profile) -> AppResult<mojang::Installed> {
    install_with_loader(app, state, &p.mc_version, &p.loader, p.loader_version.clone(), Some(&p.id)).await
}

/// Installs vanilla + optional loader. If the loader version is not pinned yet,
/// the latest stable one is chosen and saved into the profile.
async fn install_with_loader(
    app: &tauri::AppHandle,
    state: &AppState,
    mc: &str,
    loader: &str,
    loader_version: Option<String>,
    profile_id: Option<&str>,
) -> AppResult<mojang::Installed> {
    check_version_policy(&state.http, mc, loader).await?;
    match loader {
        "vanilla" => do_install(app, state, mc).await,
        "fabric" | "quilt" => {
            let lv = match loader_version {
                Some(v) => v,
                None => {
                    let v = loaders::latest_stable(&state.http, loader, mc).await?;
                    if let Some(id) = profile_id {
                        let _g = state.profiles_lock.lock().await;
                        state.profiles().await.set_loader_version(id, &v)?;
                    }
                    v
                }
            };
            let base = do_install(app, state, mc).await?;
            let layout = state.layout().await;
            loaders::apply(app, &state.http, &layout, loader, &lv, base).await
        }
        "neoforge" | "forge" => {
            let lv = match loader_version {
                Some(v) => v,
                None => {
                    let v = forge::latest_stable(&state.http, loader, mc).await?;
                    if let Some(id) = profile_id {
                        let _g = state.profiles_lock.lock().await;
                        state.profiles().await.set_loader_version(id, &v)?;
                    }
                    v
                }
            };
            let base = do_install(app, state, mc).await?;
            let layout = state.layout().await;
            forge::apply(app, &state.http, &layout, loader, &lv, base).await
        }
        other => Err(AppError::Other(format!("loader '{other}' is not supported"))),
    }
}

// ------------------------------------------------------------ Modrinth content

async fn profile_and_dir(state: &AppState, id: &str) -> AppResult<(profiles::Profile, PathBuf)> {
    let store = state.profiles().await;
    let p = store.get(id)?.clone();
    let dir = store.dir(id);
    Ok((p, dir))
}

/// Datapacks live inside a world (saves/<world>/datapacks); everything else in the profile.
/// Copies files the player picked (or dropped) into the profile: mods (.jar), resource packs,
/// shader packs and datapacks (.zip). Datapacks: world backed up first and validated.
#[tauri::command]
async fn add_local_files(state: State<'_, AppState>, profile_id: String, kind: String, paths: Vec<String>, world: Option<String>) -> AppResult<Vec<String>> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    if kind == "mod" && p.loader == "vanilla" {
        return Err(AppError::Other("vanilla profiles cannot load mods; pick Fabric, Quilt, NeoForge or Forge".into()));
    }
    let base = content_base(&dir, &kind, world.as_deref())?;
    let target = base.join(modrinth::folder_for(&kind));
    std::fs::create_dir_all(&target).map_err(|e| AppError::Storage(e.to_string()))?;
    if kind == "datapack" {
        let (d, w) = (dir.clone(), world.clone().unwrap_or_default());
        tokio::task::spawn_blocking(move || worlds::backup_world(&d, &w)).await.map_err(|e| AppError::Other(e.to_string()))??;
    }
    let want_ext = if kind == "mod" { "jar" } else { "zip" };
    let mut names = vec![];
    for path in paths {
        let src = PathBuf::from(&path);
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext != want_ext || !src.is_file() {
            return Err(AppError::Other(format!("{}: expected a .{want_ext} file", src.display())));
        }
        // Must be a real zip/jar (PK header).
        let mut head = [0u8; 2];
        use std::io::Read;
        std::fs::File::open(&src).and_then(|mut f| f.read_exact(&mut head)).map_err(|e| AppError::Storage(e.to_string()))?;
        if &head != b"PK" {
            return Err(AppError::Other(format!("{}: not a valid archive", src.display())));
        }
        let name = src.file_name().unwrap().to_string_lossy().into_owned();
        std::fs::copy(&src, target.join(&name)).map_err(|e| AppError::Storage(e.to_string()))?;
        names.push(name);
    }
    if kind == "datapack" {
        let bad = worlds::reject_invalid_datapacks(&base, &names);
        if !bad.is_empty() {
            return Err(AppError::Other(format!("not a valid datapack, removed: {}", bad.join(", "))));
        }
    }
    Ok(names)
}

fn content_base(profile_dir: &std::path::Path, kind: &str, world: Option<&str>) -> AppResult<PathBuf> {
    match (kind, world) {
        ("datapack", Some(w)) | (_, Some(w)) if !w.is_empty() => {
            if w.contains(['/', '\\']) || w.contains("..") {
                return Err(AppError::Other("invalid world name".into()));
            }
            let d = profile_dir.join("saves").join(w);
            if !d.join("level.dat").exists() {
                return Err(AppError::Other(format!("world '{w}' not found")));
            }
            Ok(d)
        }
        ("datapack", _) => Err(AppError::Other("choose a world for the datapack".into())),
        _ => Ok(profile_dir.to_path_buf()),
    }
}

#[tauri::command]
async fn list_worlds(state: State<'_, AppState>, profile_id: String) -> AppResult<Vec<String>> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    let mut out: Vec<String> = std::fs::read_dir(dir.join("saves"))
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.path().join("level.dat").exists())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    Ok(out)
}

#[tauri::command]
async fn mr_search(
    state: State<'_, AppState>,
    profile_id: String,
    query: String,
    kind: String,
    index: String,
    offset: u32,
    bridge: Option<bool>,
) -> AppResult<modrinth::SearchResult> {
    let (p, _) = profile_and_dir(&state, &profile_id).await?;
    let loader = bridge::effective_loader(&p.loader, &p.mc_version, bridge);
    modrinth::search(&state.http, &query, &kind, &p.mc_version, &loader, &index, offset).await
}

#[derive(serde::Serialize)]
struct BridgeInfo {
    #[serde(flatten)]
    bridge: bridge::Bridge,
    /// The bridge mod has a build for this game version.
    available: bool,
    /// Already installed in the profile.
    installed: bool,
}

/// Experimental loader bridge for this profile (Connector / Kilt), if any.
#[tauri::command]
async fn bridge_info(state: State<'_, AppState>, profile_id: String) -> AppResult<Option<BridgeInfo>> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    let Some(b) = bridge::for_profile(&p.loader, &p.mc_version) else { return Ok(None) };
    let available = !modrinth::compatible_versions(&state.http, b.requires[0], "mod", &p.mc_version, &p.loader).await?.is_empty();
    Ok(Some(BridgeInfo { bridge: b, available, installed: bridge::is_bridged(&dir) }))
}

#[tauri::command]
async fn mr_versions(state: State<'_, AppState>, profile_id: String, project_id: String, kind: String) -> AppResult<Vec<modrinth::Version>> {
    let (p, _) = profile_and_dir(&state, &profile_id).await?;
    modrinth::compatible_versions(&state.http, &project_id, &kind, &p.mc_version, &p.loader).await
}

#[tauri::command]
async fn mr_install(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
    project_id: String,
    version_id: Option<String>,
    kind: String,
    world: Option<String>,
    bridge: Option<bool>,
) -> AppResult<Vec<String>> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    if kind == "mod" && p.loader == "vanilla" {
        return Err(AppError::Other("vanilla profiles cannot load mods; pick Fabric, Quilt, NeoForge or Forge".into()));
    }
    let base = content_base(&dir, &kind, world.as_deref())?;
    let loader = bridge::effective_loader(&p.loader, &p.mc_version, bridge);
    if loader.contains('+') && kind == "mod" {
        // Experimental bridge: back up worlds, then make sure the bridge mods are present.
        let d = dir.clone();
        tokio::task::spawn_blocking(move || worlds::backup_stale(&d, 6 * 3600))
            .await
            .map_err(|e| AppError::Other(e.to_string()))??;
        let b = bridge::for_profile(&p.loader, &p.mc_version).ok_or_else(|| AppError::Other("no bridge for this profile".into()))?;
        for id in &b.requires {
            let present: Vec<String> = modrinth::list_installed(&state.http, &dir, &p.mc_version, &p.loader, false)
                .await
                .unwrap_or_default()
                .into_iter()
                .filter_map(|f| f.project_id)
                .collect();
            if !present.iter().any(|x| x == id) {
                modrinth::install(&app, &state.http, &dir, "mod", &p.mc_version, &p.loader, id, None).await?;
            }
        }
        return modrinth::install(&app, &state.http, &dir, "mod", &p.mc_version, &loader, &project_id, version_id.as_deref()).await;
    }
    if kind == "datapack" {
        // Safety: back up the world first, and only accept real datapacks.
        let w = world.clone().unwrap_or_default();
        let d = dir.clone();
        tokio::task::spawn_blocking(move || worlds::backup_world(&d, &w))
            .await
            .map_err(|e| AppError::Other(e.to_string()))??;
    }
    let names = modrinth::install(&app, &state.http, &base, &kind, &p.mc_version, &p.loader, &project_id, version_id.as_deref()).await?;
    if kind == "datapack" {
        let bad = worlds::reject_invalid_datapacks(&base, &names);
        if !bad.is_empty() {
            return Err(AppError::Other(format!("not a valid datapack, removed: {}", bad.join(", "))));
        }
    }
    Ok(names)
}

#[derive(serde::Serialize)]
struct ProfilePlan {
    profile_id: String,
    plan: Option<modrinth::InstallPlan>,
    error: Option<String>,
}

/// Install preview for several profiles at once (mod page "add to profiles").
#[tauri::command]
async fn mr_plan(state: State<'_, AppState>, profile_ids: Vec<String>, project_id: String, kind: String) -> AppResult<Vec<ProfilePlan>> {
    let mut jobs = vec![];
    for id in profile_ids {
        let (p, dir) = profile_and_dir(&state, &id).await?;
        let http = state.http.clone();
        let project = project_id.clone();
        let kind = kind.clone();
        jobs.push(async move {
            match modrinth::plan(&http, &dir, &kind, &p.mc_version, &p.loader, &project).await {
                Ok(plan) => ProfilePlan { profile_id: id, plan: Some(plan), error: None },
                Err(e) => ProfilePlan { profile_id: id, plan: None, error: Some(e.to_string()) },
            }
        });
    }
    Ok(futures::future::join_all(jobs).await)
}

#[tauri::command]
async fn transfer_preview(state: State<'_, AppState>, from_id: String, to_id: String) -> AppResult<Vec<modrinth::TransferItem>> {
    let (from, from_dir) = profile_and_dir(&state, &from_id).await?;
    let (to, to_dir) = profile_and_dir(&state, &to_id).await?;
    modrinth::transfer_preview(&state.http, &from_dir, &from.mc_version, &from.loader, &to_dir, &to.mc_version, &to.loader).await
}

/// Copies a file that is not on Modrinth to another profile with the same game version and loader.
#[tauri::command]
async fn copy_content(state: State<'_, AppState>, from_id: String, to_id: String, kind: String, file_name: String) -> AppResult<String> {
    let (_, from_dir) = profile_and_dir(&state, &from_id).await?;
    let (_, to_dir) = profile_and_dir(&state, &to_id).await?;
    let src = modrinth::resolve_file(&from_dir, &kind, &file_name)?;
    let name = file_name.trim_end_matches(".disabled").to_string();
    let dest_dir = to_dir.join(modrinth::folder_for(&kind));
    std::fs::create_dir_all(&dest_dir).map_err(|e| AppError::Storage(e.to_string()))?;
    let dest = dest_dir.join(&name);
    if dest.exists() {
        return Err(AppError::Other(format!("{name} already exists")));
    }
    std::fs::copy(&src, &dest).map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(name)
}

#[tauri::command]
async fn list_content(
    state: State<'_, AppState>,
    profile_id: String,
    with_updates: bool,
    world: Option<String>,
) -> AppResult<Vec<modrinth::InstalledFile>> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    let base = content_base(&dir, "", world.as_deref())?;
    modrinth::list_installed(&state.http, &base, &p.mc_version, &p.loader, with_updates).await
}

#[tauri::command]
async fn set_content_enabled(
    state: State<'_, AppState>,
    profile_id: String,
    kind: String,
    file_name: String,
    enabled: bool,
    world: Option<String>,
) -> AppResult<()> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    modrinth::set_enabled(&content_base(&dir, &kind, world.as_deref())?, &kind, &file_name, enabled)
}

#[tauri::command]
async fn remove_content(state: State<'_, AppState>, profile_id: String, kind: String, file_name: String, world: Option<String>) -> AppResult<()> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    modrinth::remove(&content_base(&dir, &kind, world.as_deref())?, &kind, &file_name)
}

#[tauri::command]
async fn update_content(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
    kind: String,
    file_name: String,
    version_id: String,
    world: Option<String>,
) -> AppResult<String> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    let base = content_base(&dir, &kind, world.as_deref())?;
    modrinth::update_file(&app, &state.http, &base, &kind, &file_name, &version_id).await
}

// ------------------------------------------------------------ crash reports

#[derive(serde::Serialize)]
struct CrashReport {
    file_name: String,
    path: String,
    modified: u64,
    /// "Description: ..." line and the first lines of the stack trace.
    summary: String,
}

/// Newest crash report of a profile, if any was written after `since` (unix secs).
#[tauri::command]
async fn latest_crash_report(state: State<'_, AppState>, profile_id: String, since: u64) -> AppResult<Option<CrashReport>> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    let Ok(rd) = std::fs::read_dir(dir.join("crash-reports")) else { return Ok(None) };
    let newest = rd
        .filter_map(Result::ok)
        .filter_map(|e| {
            let m = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some((m, e.path()))
        })
        .filter(|(m, _)| *m + 5 >= since)
        .max_by_key(|(m, _)| *m);
    let Some((modified, path)) = newest else { return Ok(None) };
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut summary = vec![];
    let mut lines = text.lines();
    while let Some(l) = lines.next() {
        if l.starts_with("Description:") {
            summary.push(l.to_string());
            lines.next(); // blank line
            summary.extend(lines.by_ref().take(8).map(String::from));
            break;
        }
    }
    Ok(Some(CrashReport {
        file_name: path.file_name().unwrap().to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        modified,
        summary: summary.join("\n"),
    }))
}

/// Crash assistant: problems found after a game exit (or for a chosen crash report).
#[tauri::command]
async fn analyze_crash(
    state: State<'_, AppState>,
    profile_id: String,
    since: u64,
    exit_code: Option<i32>,
    file: Option<String>,
) -> AppResult<crash::Analysis> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    let ram = p.ram_mb.unwrap_or(state.settings.lock().await.ram_mb);
    let chosen = match file {
        Some(f) => {
            let path = dir.join("crash-reports").join(&f);
            if f.contains("..") || f.contains(['/', '\\']) || !path.is_file() {
                return Err(AppError::Other("crash report not found".into()));
            }
            Some(path)
        }
        None => None,
    };
    tokio::task::spawn_blocking(move || crash::analyze(&dir, since, exit_code, ram, chosen.as_deref()))
        .await
        .map_err(|e| AppError::Other(e.to_string()))
}

async fn invite_check(state: &AppState) -> invite::Status {
    let revoked = tokio::time::timeout(std::time::Duration::from_secs(5), invite::revoked(&state.http)).await.unwrap_or_default();
    let dir = state.app_data.clone();
    let device = tokio::task::spawn_blocking(move || invite::device_hash(&dir)).await.unwrap_or_default();
    invite::status(&state.app_data, &device, &revoked)
}

/// Invite code state: the UI blocks the launcher until a valid code is active on this PC.
#[tauri::command]
async fn invite_status(state: State<'_, AppState>) -> AppResult<invite::Status> {
    Ok(invite_check(&state).await)
}

/// Enters an invite code on this PC (single use, see invite.rs). No Microsoft sign-in needed for this step.
#[tauri::command]
async fn invite_activate(state: State<'_, AppState>, code: String) -> AppResult<invite::Status> {
    let dir = state.app_data.clone();
    let device = tokio::task::spawn_blocking(move || invite::device_hash(&dir)).await.map_err(|e| AppError::Other(e.to_string()))?;
    invite::activate(&state.http, &state.app_data, &code, &device).await?;
    Ok(invite_check(&state).await)
}

#[tauri::command]
async fn viento_account_get(state: State<'_, AppState>) -> AppResult<Option<vaccount::VientoAccount>> {
    Ok(vaccount::load(&state.app_data))
}

/// Optional local Viento account (email required, phone optional). Not a game login.
#[tauri::command]
async fn viento_account_save(state: State<'_, AppState>, name: String, email: String, phone: String) -> AppResult<vaccount::VientoAccount> {
    vaccount::save(&state.app_data, &name, &email, &phone)
}

#[tauri::command]
async fn viento_account_delete(state: State<'_, AppState>) -> AppResult<()> {
    vaccount::delete(&state.app_data);
    Ok(())
}

#[tauri::command]
async fn viento_shader_status(state: State<'_, AppState>, profile_id: String) -> AppResult<shaders::Status> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    Ok(shaders::status(&dir))
}

/// Installs a shader loader if missing (Iris; Oculus on Forge / old NeoForge, with Embeddium),
/// then Viento Shader (Photon, renamed) and turns it on.
#[tauri::command]
async fn install_viento_shader(app: tauri::AppHandle, state: State<'_, AppState>, profile_id: String, activate: bool) -> AppResult<String> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    if !matches!(p.loader.as_str(), "fabric" | "quilt" | "neoforge" | "forge") {
        return Err(AppError::Other("shaders need a mod loader (Fabric, Quilt, NeoForge or Forge)".into()));
    }
    // Iris = YL57xq9U, Oculus = GchcoXML
    let have = modrinth::list_installed(&state.http, &dir, &p.mc_version, &p.loader, false)
        .await
        .unwrap_or_default()
        .into_iter()
        .any(|f| matches!(f.project_id.as_deref(), Some("YL57xq9U") | Some("GchcoXML")));
    if !have {
        let mut chosen = None;
        for id in ["iris", "oculus"] {
            if modrinth::plan(&state.http, &dir, "mod", &p.mc_version, &p.loader, id).await.map(|x| x.compatible).unwrap_or(false) {
                chosen = Some(id);
                break;
            }
        }
        let id = chosen.ok_or_else(|| AppError::Other(format!("no shader loader (Iris/Oculus) for {} {}", p.loader, p.mc_version)))?;
        modrinth::install(&app, &state.http, &dir, "mod", &p.mc_version, &p.loader, id, None).await?;
    }
    shaders::install(&state.http, &dir, &p.mc_version, activate).await
}

#[tauri::command]
async fn activate_viento_shader(state: State<'_, AppState>, profile_id: String) -> AppResult<()> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    shaders::activate(&dir)
}

/// Mods added / removed / updated since the last launch that did not crash.
#[tauri::command]
async fn modlist_changes(state: State<'_, AppState>, profile_id: String) -> AppResult<Option<modlist::SinceOk>> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    tokio::task::spawn_blocking(move || modlist::since_last_ok(&dir)).await.map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
async fn modlist_history(state: State<'_, AppState>, profile_id: String) -> AppResult<Vec<modlist::HistoryItem>> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    tokio::task::spawn_blocking(move || modlist::history(&dir)).await.map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
async fn list_crash_reports(state: State<'_, AppState>, profile_id: String) -> AppResult<Vec<crash::FileRef>> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    Ok(crash::list_reports(&dir))
}

/// Applies a crash assistant fix: "disable" (mod file), "reset_config" (config path), "ram" (MB).
/// ("install" goes through mr_install from the UI.)
#[tauri::command]
async fn crash_fix(state: State<'_, AppState>, profile_id: String, kind: String, arg: String) -> AppResult<String> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    match kind.as_str() {
        "disable" => {
            modrinth::set_enabled(&dir, "mod", &arg, false)?;
            Ok(arg)
        }
        "reset_config" => crash::reset_config(&dir, &arg).map_err(AppError::Other),
        "ram" => {
            let mb: u32 = arg.parse().map_err(|_| AppError::Other("bad RAM value".into()))?;
            let _g = state.profiles_lock.lock().await;
            state.profiles().await.update(
                &p.id,
                profiles::ProfileInput {
                    name: p.name.clone(),
                    mc_version: p.mc_version.clone(),
                    loader: p.loader.clone(),
                    loader_version: p.loader_version.clone(),
                    ram_mb: Some(mb.clamp(1024, 32768)),
                    color: p.color.clone(),
                },
            )?;
            Ok(mb.to_string())
        }
        _ => Err(AppError::Other(format!("unknown fix {kind}"))),
    }
}

#[derive(serde::Serialize)]
struct Screenshot {
    profile_id: String,
    profile_name: String,
    name: String,
    path: String,
    size: u64,
    modified: u64,
}

/// Screenshots (F2 in game) of one profile or of all profiles, newest first.
#[tauri::command]
async fn list_screenshots(app: tauri::AppHandle, state: State<'_, AppState>, profile_id: Option<String>) -> AppResult<Vec<Screenshot>> {
    let store = state.profiles().await;
    let mut out = vec![];
    for p in store.list.iter().filter(|p| profile_id.as_deref().map_or(true, |id| id == p.id)) {
        let dir = store.dir(&p.id).join("screenshots");
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        // Let the webview show these files (asset protocol), only this folder.
        let _ = app.asset_protocol_scope().allow_directory(&dir, false);
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.to_lowercase().ends_with(".png") {
                continue;
            }
            let meta = e.metadata().ok();
            out.push(Screenshot {
                profile_id: p.id.clone(),
                profile_name: p.name.clone(),
                name,
                path: e.path().to_string_lossy().into_owned(),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified: meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
            });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(out)
}

/// A screenshot path must be a PNG inside some profile's screenshots folder.
async fn checked_screenshot(state: &AppState, path: &str) -> AppResult<std::path::PathBuf> {
    let root = state.layout().await.root;
    let p = std::path::PathBuf::from(path);
    let ok = p.starts_with(&root)
        && !path.contains("..")
        && p.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "screenshots")
        && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    if !ok {
        return Err(AppError::Other("not a screenshot".into()));
    }
    Ok(p)
}

#[tauri::command]
async fn delete_screenshot(state: State<'_, AppState>, path: String) -> AppResult<()> {
    let p = checked_screenshot(&state, &path).await?;
    std::fs::remove_file(p).map_err(|e| AppError::Storage(e.to_string()))
}

#[tauri::command]
async fn reveal_screenshot(app: tauri::AppHandle, state: State<'_, AppState>, path: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let p = checked_screenshot(&state, &path).await?;
    app.opener().reveal_item_in_dir(p).map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
async fn open_path(app: tauri::AppHandle, state: State<'_, AppState>, path: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    // Only paths inside the data folder.
    let root = state.layout().await.root;
    let p = std::path::PathBuf::from(&path);
    if !p.starts_with(&root) || path.contains("..") {
        return Err(AppError::Other("path outside the data folder".into()));
    }
    app.opener().open_path(path, None::<&str>).map_err(|e| AppError::Other(e.to_string()))
}

// ------------------------------------------------------------ modpacks

#[tauri::command]
async fn mr_search_modpacks(state: State<'_, AppState>, query: String, index: String, offset: u32) -> AppResult<modrinth::SearchResult> {
    modrinth::search_modpacks(&state.http, &query, &index, offset).await
}

#[tauri::command]
async fn mr_install_modpack(app: tauri::AppHandle, state: State<'_, AppState>, project_id: String) -> AppResult<String> {
    let layout = state.layout().await;
    std::fs::create_dir_all(layout.tmp()).map_err(|e| AppError::Storage(e.to_string()))?;
    let _g = state.profiles_lock.lock().await;
    modpack::import_from_modrinth(&app, &state.http, &layout.root, &layout.tmp(), &project_id).await
}

#[tauri::command]
async fn import_mrpack(app: tauri::AppHandle, state: State<'_, AppState>, path: String) -> AppResult<String> {
    let layout = state.layout().await;
    let _g = state.profiles_lock.lock().await;
    modpack::import(&app, &state.http, &layout.root, std::path::Path::new(&path), "#7c8cff").await
}

#[tauri::command]
async fn export_mrpack(state: State<'_, AppState>, profile_id: String, dest: String) -> AppResult<()> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    modpack::export(&state.http, &dir, &p.name, &p.mc_version, &p.loader, p.loader_version.as_deref(), std::path::Path::new(&dest)).await
}

// ------------------------------------------------------------ CurseForge

fn cf(state: &AppState) -> AppResult<&reqwest::Client> {
    state.cf_http.as_ref().ok_or_else(|| AppError::Other("cf_no_key".into()))
}

#[tauri::command]
fn cf_available(state: State<'_, AppState>) -> bool {
    state.cf_http.is_some()
}

#[tauri::command]
async fn cf_search(
    state: State<'_, AppState>,
    profile_id: String,
    query: String,
    kind: String,
    index: String,
    offset: u32,
) -> AppResult<curseforge::SearchResult> {
    let (p, _) = profile_and_dir(&state, &profile_id).await?;
    curseforge::search(cf(&state)?, &query, &kind, &p.mc_version, &p.loader, &index, offset).await
}

#[tauri::command]
async fn cf_install(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
    mod_id: u64,
    kind: String,
) -> AppResult<curseforge::InstallResult> {
    let (p, dir) = profile_and_dir(&state, &profile_id).await?;
    if kind == "mod" && p.loader == "vanilla" {
        return Err(AppError::Other("vanilla profiles cannot load mods; pick Fabric, Quilt, NeoForge or Forge".into()));
    }
    curseforge::install(&app, cf(&state)?, &dir, &kind, &p.mc_version, &p.loader, mod_id).await
}

#[tauri::command]
async fn list_loader_versions(state: State<'_, AppState>, loader: String, mc: String) -> AppResult<Vec<loaders::LoaderVersion>> {
    match loader.as_str() {
        "neoforge" | "forge" => forge::list_versions(&state.http, &loader, &mc).await,
        _ => loaders::list_versions(&state.http, &loader, &mc).await,
    }
}

#[tauri::command]
async fn install_profile(app: tauri::AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    let p = state.profiles().await.get(&id)?.clone();
    install_profile_inner(&app, &state, &p).await?;
    apply_perf_to_profile(&app, &state, &p).await
}

/// Brings one profile in line with the global performance mode and the Viento HUD setting.
async fn apply_perf_to_profile(app: &tauri::AppHandle, state: &AppState, p: &profiles::Profile) -> AppResult<()> {
    let (mode, hud_on, emotes, cosmetics, opt_on, cats) = {
        let s = state.settings.lock().await;
        let cats = s.hw_categories.clone().or_else(|| s.hardware.as_ref().map(hardware::classify)).unwrap_or_default();
        (s.performance_mode.clone().unwrap_or_else(|| "normal".into()), s.viento_hud, s.emotes, s.cosmetics, s.optimization, cats)
    };
    let dir = state.profiles().await.dir(&p.id);
    let (mods, opts) = if opt_on { (hardware::plan_mods(&cats), hardware::plan_options(&cats)) } else { (vec![], vec![]) };
    perf::apply(app, &state.http, &dir, &p.mc_version, &p.loader, &mode, &mods, &opts).await?;
    hud::ensure(app, &state.http, &dir, &p.mc_version, &p.loader, hud_on, &mode).await?;
    extras::ensure(app, &state.http, &dir, &p.mc_version, &p.loader, &extras::EMOTES, emotes).await?;
    extras::ensure(app, &state.http, &dir, &p.mc_version, &p.loader, &extras::COSMETICS, cosmetics).await
}

// ------------------------------------------------------------ skins

#[tauri::command]
async fn skin_profile(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<skins::Profile> {
    let p = active_player(&app, &state).await?;
    skins::profile(&state.http, &p.access_token).await
}

#[tauri::command]
async fn skin_upload(app: tauri::AppHandle, state: State<'_, AppState>, path: String, variant: String) -> AppResult<skins::Profile> {
    let p = active_player(&app, &state).await?;
    let variant = if variant == "slim" { "slim" } else { "classic" };
    skins::upload(&state.http, &p.access_token, std::path::Path::new(&path), variant).await
}

#[tauri::command]
async fn skin_reset(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<skins::Profile> {
    let p = active_player(&app, &state).await?;
    skins::reset(&state.http, &p.access_token).await
}

#[tauri::command]
async fn cape_set(app: tauri::AppHandle, state: State<'_, AppState>, cape_id: Option<String>) -> AppResult<skins::Profile> {
    let p = active_player(&app, &state).await?;
    skins::set_cape(&state.http, &p.access_token, cape_id.as_deref()).await
}

/// Saves an edited skin (PNG bytes from the editor) into the data folder and returns its path.
#[tauri::command]
async fn save_skin_png(state: State<'_, AppState>, bytes: Vec<u8>, name: String) -> AppResult<String> {
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.len() > 512 * 1024 {
        return Err(AppError::Other("invalid PNG".into()));
    }
    let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
    let dir = state.layout().await.root.join("skins");
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Storage(e.to_string()))?;
    let path = dir.join(format!("{}.png", if safe.is_empty() { "skin".into() } else { safe }));
    std::fs::write(&path, bytes).map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
async fn get_news(state: State<'_, AppState>) -> AppResult<Vec<news::NewsItem>> {
    news::fetch(&state.http).await
}

#[tauri::command]
fn hud_supported(mc: String, loader: String) -> bool {
    hud::supported(&mc, &loader)
}

// ------------------------------------------------------------ servers

#[tauri::command]
async fn list_servers(state: State<'_, AppState>) -> AppResult<Vec<servers::Server>> {
    Ok(servers::load(&state.layout().await.root))
}

#[tauri::command]
async fn add_server(state: State<'_, AppState>, name: String, address: String) -> AppResult<Vec<servers::Server>> {
    servers::split_address(&address)?;
    let root = state.layout().await.root;
    let mut list = servers::load(&root);
    list.push(servers::Server { id: profiles::new_id(), name: name.trim().chars().take(48).collect(), address: address.trim().to_string() });
    servers::save(&root, &list)?;
    Ok(list)
}

#[tauri::command]
async fn remove_server(state: State<'_, AppState>, id: String) -> AppResult<Vec<servers::Server>> {
    let root = state.layout().await.root;
    let mut list = servers::load(&root);
    list.retain(|s| s.id != id);
    servers::save(&root, &list)?;
    Ok(list)
}

#[tauri::command]
async fn ping_server(address: String) -> servers::Status {
    servers::ping(&address).await
}

// ------------------------------------------------------------ worlds

#[derive(serde::Serialize)]
struct WorldInfo {
    name: String,
    size_bytes: u64,
    modified: u64,
    path: String,
}

fn dir_size(p: &std::path::Path) -> u64 {
    std::fs::read_dir(p)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| if e.path().is_dir() { dir_size(&e.path()) } else { e.metadata().map(|m| m.len()).unwrap_or(0) })
                .sum()
        })
        .unwrap_or(0)
}

fn modified_secs(p: &std::path::Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[tauri::command]
async fn list_world_details(state: State<'_, AppState>, profile_id: String) -> AppResult<Vec<WorldInfo>> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    let saves = dir.join("saves");
    tokio::task::spawn_blocking(move || {
        let mut v: Vec<WorldInfo> = std::fs::read_dir(&saves)
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .filter(|e| e.path().join("level.dat").exists())
                    .map(|e| WorldInfo {
                        name: e.file_name().to_string_lossy().into_owned(),
                        size_bytes: dir_size(&e.path()),
                        modified: modified_secs(&e.path().join("level.dat")),
                        path: e.path().to_string_lossy().into_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.modified.cmp(&a.modified));
        v
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
async fn list_backups(state: State<'_, AppState>, profile_id: String) -> AppResult<Vec<WorldInfo>> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    let mut v: Vec<WorldInfo> = std::fs::read_dir(dir.join("backups"))
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().ends_with(".zip"))
                .map(|e| WorldInfo {
                    name: e.file_name().to_string_lossy().into_owned(),
                    size_bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
                    modified: modified_secs(&e.path()),
                    path: e.path().to_string_lossy().into_owned(),
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(v)
}

#[tauri::command]
async fn backup_world(state: State<'_, AppState>, profile_id: String, world: String) -> AppResult<String> {
    let (_, dir) = profile_and_dir(&state, &profile_id).await?;
    content_base(&dir, "datapack", Some(&world))?; // validates the world name
    tokio::task::spawn_blocking(move || worlds::backup_world(&dir, &world))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
        .map(|p| p.to_string_lossy().into_owned())
}

/// Saves the performance mode and applies it to every profile (only the light/normal
/// difference changes; everything else in the profiles is left alone).
#[tauri::command]
async fn set_performance_mode(app: tauri::AppHandle, state: State<'_, AppState>, mode: String) -> AppResult<SettingsView> {
    if mode != "light" && mode != "normal" {
        return Err(AppError::Other("mode must be light or normal".into()));
    }
    {
        let mut s = state.settings.lock().await;
        s.performance_mode = Some(mode.clone());
        settings::save(&state.settings_path, &s)?;
    }
    let list = state.profiles().await.list.clone();
    let total = list.len() as u64;
    for (i, p) in list.iter().enumerate() {
        download::emit(&app, "perf", i as u64, total);
        apply_perf_to_profile(&app, &state, p).await?;
    }
    download::emit(&app, "done", total, total);
    Ok(settings_view(&state).await)
}

/// Skin/cape PNG from Mojang's texture server as a data URL (avoids CORS in the 3D viewer).
#[tauri::command]
async fn texture_data_url(state: State<'_, AppState>, url: String) -> AppResult<String> {
    use base64::Engine;
    let u = reqwest::Url::parse(&url).map_err(|e| AppError::Other(e.to_string()))?;
    if u.host_str() != Some("textures.minecraft.net") {
        return Err(AppError::Other("only Minecraft textures are allowed".into()));
    }
    let bytes = state.http.get(u).send().await?.error_for_status()?.bytes().await?;
    if bytes.len() > 1024 * 1024 {
        return Err(AppError::Other("texture too large".into()));
    }
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

#[derive(serde::Serialize)]
struct ScanResult {
    hardware: hardware::Hardware,
    categories: hardware::Categories,
    mods: Vec<String>,
    ram_mb: u32,
}

fn scan_result(h: hardware::Hardware, c: hardware::Categories) -> ScanResult {
    let mods = hardware::plan_mods(&c).into_iter().map(String::from).collect();
    let ram_mb = hardware::recommended_ram(h.ram_mb);
    ScanResult { hardware: h, categories: c, mods, ram_mb }
}

/// Reads this PC's hardware (locally; the optional ping only opens a connection to Mojang),
/// saves it, sets the recommended RAM and returns the plan.
#[tauri::command]
async fn scan_hardware(state: State<'_, AppState>, with_ping: bool) -> AppResult<ScanResult> {
    let mut h = tokio::task::spawn_blocking(hardware::detect).await.map_err(|e| AppError::Other(e.to_string()))?;
    if with_ping {
        h.ping_ms = hardware::ping().await;
    }
    let c = hardware::classify(&h);
    let r = scan_result(h.clone(), c.clone());
    let mut s = state.settings.lock().await;
    s.hardware = Some(h);
    s.hw_categories = Some(c);
    s.ram_mb = r.ram_mb;
    settings::save(&state.settings_path, &s)?;
    Ok(r)
}

/// Current plan (from the saved scan / chosen categories) without scanning again.
#[tauri::command]
async fn optimization_plan(state: State<'_, AppState>) -> AppResult<Option<ScanResult>> {
    let s = state.settings.lock().await;
    let Some(h) = s.hardware.clone() else { return Ok(None) };
    let c = s.hw_categories.clone().unwrap_or_else(|| hardware::classify(&h));
    Ok(Some(scan_result(h, c)))
}

/// Turns smart optimization on/off and/or changes the weak areas, then updates every profile.
#[tauri::command]
async fn set_optimization(app: tauri::AppHandle, state: State<'_, AppState>, enabled: bool, categories: Option<hardware::Categories>) -> AppResult<SettingsView> {
    {
        let mut s = state.settings.lock().await;
        s.optimization = enabled;
        if categories.is_some() {
            s.hw_categories = categories;
        }
        settings::save(&state.settings_path, &s)?;
    }
    let list = state.profiles().await.list.clone();
    let total = list.len() as u64;
    for (i, p) in list.iter().enumerate() {
        download::emit(&app, "perf", i as u64, total);
        apply_perf_to_profile(&app, &state, p).await?;
    }
    download::emit(&app, "done", total, total);
    Ok(settings_view(&state).await)
}

/// Returns a valid Minecraft session for the active account, refreshing it silently if needed.
async fn active_player(app: &tauri::AppHandle, state: &AppState) -> AppResult<launch::Player> {
    let (uuid, name) = {
        let store = state.store.lock().await;
        let uuid = store.active.clone().ok_or(AppError::AccountNotFound)?;
        let name = store.views().into_iter().find(|a| a.uuid == uuid).map(|a| a.name).unwrap_or_default();
        (uuid, name)
    };
    if let Some(s) = state.sessions.lock().await.get(&uuid) {
        if s.expires_at > Instant::now() {
            return Ok(launch::Player { name, uuid, access_token: s.access_token.clone() });
        }
    }
    let rt = state.store.lock().await.refresh_token(&uuid)?;
    let ms = auth::refresh(&state.http, &rt).await?;
    let mc = auth::minecraft_login(app, &state.http, &ms.access_token).await?;
    remember_session(state, &mc, &ms.refresh_token).await?;
    Ok(launch::Player { name: mc.name, uuid: mc.uuid, access_token: mc.access_token })
}

#[tauri::command]
async fn launch_game(app: tauri::AppHandle, state: State<'_, AppState>, id: String, server: Option<String>) -> AppResult<u32> {
    let p = state.profiles().await.get(&id)?.clone();
    if !invite_check(&state).await.active {
        return Err(AppError::Other("invite_required".into()));
    }
    // Sign-in and ownership check come first: no game without a verified account.
    let player = active_player(&app, &state).await?;
    let installed = install_profile_inner(&app, &state, &p).await?;
    apply_perf_to_profile(&app, &state, &p).await?;
    let layout = state.layout().await;
    // Experimental loader bridges can break worlds: keep a daily backup of each world.
    let dir = state.profiles().await.dir(&p.id);
    if bridge::is_bridged(&dir) {
        let _ = tokio::task::spawn_blocking(move || worlds::backup_stale(&dir, 24 * 3600)).await;
    }
    let s = state.settings.lock().await.clone();
    let opts = launch::LaunchOptions {
        instance: p.id.clone(),
        ram_mb: p.ram_mb.unwrap_or(s.ram_mb),
        extra_jvm_args: s.extra_jvm_args,
        server,
    };
    let (java, args, cwd) = launch::build_command(&layout, &installed, &player, &opts)?;
    let hist_dir = state.profiles().await.dir(&p.id);
    {
        let d = hist_dir.clone();
        let _ = tokio::task::spawn_blocking(move || modlist::record_launch(&d)).await;
    }
    let pid = launch::spawn(app, java, args, cwd, Some(hist_dir))?;
    rpc::send(rpc::Msg::Playing { mc: p.mc_version.clone(), loader: p.loader.clone(), profile: p.name.clone() });
    let _g = state.profiles_lock.lock().await;
    state.profiles().await.touch_played(&p.id)?;
    Ok(pid)
}

/// Dev-only: experimental bridges (Connector on NeoForge 1.21.1, Kilt on Fabric 1.21.1) + stale world backups.
#[cfg(debug_assertions)]
fn selftest_bridge(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let dir = state.layout().await.root.join("selftest-bridge");
        let _ = std::fs::remove_dir_all(&dir);
        let r: AppResult<()> = async {
            for (host, mc) in [("neoforge", "1.21.1"), ("fabric", "1.21.1"), ("forge", "1.20.1"), ("quilt", "1.21.1")] {
                let d = dir.join(host);
                let b = bridge::for_profile(host, mc);
                println!("[{host} {mc}] bridge: {:?}", b.as_ref().map(|b| (b.name, b.guest)));
                let Some(b) = b else { continue };
                let loader = bridge::effective_loader(host, mc, Some(true));
                let mut pick = None;
                for page in 0..6 {
                    let hits = modrinth::search(&state.http, "", "mod", mc, &loader, "downloads", page * 20).await?;
                    pick = hits.hits.into_iter().find(|h| {
                        h.display_categories.iter().any(|c| c == b.guest) && !h.display_categories.iter().any(|c| c == host) && h.project_id != "P7dR8mSH"
                    });
                    if pick.is_some() {
                        break;
                    }
                }
                let guest_only = pick.ok_or_else(|| AppError::Other("no guest-only mod in results".into()))?;
                // Fabric API on Connector must turn into Forgified Fabric API.
                if b.name == "connector" {
                    let n = modrinth::install(&app, &state.http, &d, "mod", mc, &loader, "P7dR8mSH", None).await?;
                    println!("  fabric api via connector -> {n:?}");
                }
                println!("  guest-only pick: {} ({})", guest_only.title, guest_only.project_id);
                for id in &b.requires {
                    let n = modrinth::install(&app, &state.http, &d, "mod", mc, host, id, None).await?;
                    println!("  bridge mod: {n:?}");
                }
                let n = modrinth::install(&app, &state.http, &d, "mod", mc, &loader, &guest_only.project_id, None).await?;
                println!("  bridged install: {n:?}");
                println!("  is_bridged: {}", bridge::is_bridged(&d));
            }
            let w = dir.join("worldtest");
            std::fs::create_dir_all(w.join("saves/My World/region")).unwrap();
            std::fs::write(w.join("saves/My World/level.dat"), b"x").unwrap();
            println!("backup 1: {:?}", worlds::backup_stale(&w, 3600)?);
            println!("backup 2 (should be empty): {:?}", worlds::backup_stale(&w, 3600)?);
            Ok(())
        }
        .await;
        match r {
            Ok(()) => println!("SELFTEST BRIDGE OK"),
            Err(e) => println!("SELFTEST BRIDGE FAILED: {e}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
        app.exit(0);
    });
}

/// Dev-only: Modrinth round trip in a throwaway folder (install with dependencies, list, disable, remove).
#[cfg(debug_assertions)]
fn selftest_modrinth(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let dir = state.layout().await.root.join("selftest-modrinth");
        let _ = std::fs::remove_dir_all(&dir);
        let r: AppResult<()> = async {
            let hits = modrinth::search(&state.http, "mod menu", "mod", "1.21.4", "fabric", "relevance", 0).await?;
            println!("search hits: {} (first: {})", hits.total_hits, hits.hits.first().map(|h| h.title.as_str()).unwrap_or("-"));
            let names = modrinth::install(&app, &state.http, &dir, "mod", "1.21.4", "fabric", "mOgUt4GM", None).await?;
            println!("installed: {names:?}");
            let list = modrinth::list_installed(&state.http, &dir, "1.21.4", "fabric", true).await?;
            for f in &list {
                println!("  {} | {:?} | {:?} | update={:?}", f.file_name, f.title, f.version_number, f.update.as_ref().map(|u| &u.version_number));
            }
            let first = &list[0];
            modrinth::set_enabled(&dir, "mod", &first.file_name, false)?;
            let after = modrinth::list_installed(&state.http, &dir, "1.21.4", "fabric", false).await?;
            println!("disabled ok: {}", after.iter().any(|f| !f.enabled && f.title == first.title));
            let disabled = after.iter().find(|f| !f.enabled).unwrap();
            modrinth::remove(&dir, "mod", &disabled.file_name)?;
            println!("remaining after remove: {}", modrinth::list_installed(&state.http, &dir, "1.21.4", "fabric", false).await?.len());
            Ok(())
        }
        .await;
        match r {
            Ok(()) => println!("SELFTEST MODRINTH OK"),
            Err(e) => println!("SELFTEST MODRINTH FAILED: {e}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
        app.exit(0);
    });
}

/// Dev-only: install plan (deps/conflicts), transfer preview and crash analysis in throwaway folders.
#[cfg(debug_assertions)]
fn selftest_plan(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let root = state.layout().await.root.join("selftest-plan");
        let _ = std::fs::remove_dir_all(&root);
        let a = root.join("a");
        let b = root.join("b");
        let r: AppResult<()> = async {
            modrinth::install(&app, &state.http, &a, "mod", "1.21.4", "fabric", "mOgUt4GM", None).await?;
            let p = modrinth::plan(&state.http, &a, "mod", "1.21.4", "fabric", "mOgUt4GM").await?;
            println!("plan modmenu: compatible={} already={}", p.compatible, p.already_installed);
            let p = modrinth::plan(&state.http, &a, "mod", "1.21.4", "fabric", "sodium-extra").await?;
            println!(
                "plan sodium-extra: {:?} required={:?} optional={:?} conflicts={:?}",
                p.version_number,
                p.required.iter().map(|r| format!("{}{}", r.title, if r.installed { "(have)" } else { "" })).collect::<Vec<_>>(),
                p.optional.iter().map(|r| r.title.clone()).collect::<Vec<_>>(),
                p.conflicts.iter().map(|c| c.title.clone()).collect::<Vec<_>>()
            );
            let v = shaders::install(&state.http, &a, "1.21.4", true).await?;
            println!("viento shader from photon {v}: active={}", shaders::status(&a).active);
            let c = root.join("c");
            let iris_ok = modrinth::plan(&state.http, &c, "mod", "1.20.1", "forge", "iris").await?.compatible;
            let oc = modrinth::plan(&state.http, &c, "mod", "1.20.1", "forge", "oculus").await?;
            println!("forge 1.20.1: iris={iris_ok} oculus={} required={:?}", oc.compatible, oc.required.iter().map(|r| r.title.clone()).collect::<Vec<_>>());
            modrinth::install(&app, &state.http, &c, "mod", "1.20.1", "forge", "oculus", None).await?;
            shaders::install(&state.http, &c, "1.20.1", true).await?;
            println!("forge viento shader: active={} oculus_cfg={}", shaders::status(&c).active, c.join("config").join("oculus.properties").exists());
            let p = modrinth::plan(&state.http, &a, "mod", "1.21.4", "vanilla", "mOgUt4GM").await?;
            println!("plan on vanilla: compatible={}", p.compatible);
            std::fs::create_dir_all(&b).ok();
            std::fs::write(a.join("mods").join("local-test.jar"), b"not a real jar").ok();
            for (mc, loader) in [("1.21.1", "fabric"), ("1.21.4", "fabric"), ("1.21.4", "vanilla")] {
                let t = modrinth::transfer_preview(&state.http, &a, "1.21.4", "fabric", &b, mc, loader).await?;
                println!("transfer -> {mc} {loader}: {:?}", t.iter().map(|i| format!("{}={}", i.title, i.status)).collect::<Vec<_>>());
            }
            std::fs::create_dir_all(a.join("crash-reports")).ok();
            std::fs::write(
                a.join("crash-reports").join("crash-test.txt"),
                "Description: test

- Mod 'Mod Menu' (modmenu) 13.0.0 requires version 0.110.0 or later of 'Fabric API' (fabric-api), which is missing!
java.lang.OutOfMemoryError: Java heap space
",
            )
            .ok();
            let an = crash::analyze(&a, 0, Some(1), 4096, None);
            println!(
                "crash: crashed={} files={} problems={:?}",
                an.crashed,
                an.files.len(),
                an.problems.iter().map(|p| format!("{}:{:?}", p.id, p.actions.iter().map(|x| format!("{}={}", x.kind, x.arg)).collect::<Vec<_>>())).collect::<Vec<_>>()
            );
            Ok(())
        }
        .await;
        match r {
            Ok(()) => println!("SELFTEST PLAN OK"),
            Err(e) => println!("SELFTEST PLAN FAILED: {e}"),
        }
        let _ = std::fs::remove_dir_all(&root);
        app.exit(0);
    });
}

/// Dev-only: share code round trip + version policy checks.
#[cfg(debug_assertions)]
fn selftest_share(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let root = state.layout().await.root;
        let src = root.join("selftest-share");
        let _ = std::fs::remove_dir_all(&src);
        let mut new_id = None;
        let r: AppResult<()> = async {
            for (mc, l) in [("1.7.10", "vanilla"), ("1.8.9", "vanilla"), ("1.8.9", "fabric"), ("1.12.2", "forge"), ("26.3", "fabric")] {
                println!("policy {mc} {l}: {}", match check_version_policy(&state.http, mc, l).await { Ok(()) => "ok".into(), Err(e) => format!("blocked ({e})") });
            }
            modrinth::install(&app, &state.http, &src, "mod", "1.21.4", "fabric", "modmenu", None).await?;
            let res = share::create(&state.http, &src, "Share test", "1.21.4", "fabric", Some("0.16.14")).await?;
            println!("code ({} chars, {} files, skipped {:?}): {}...", res.code.len(), res.count, res.skipped, &res.code[..40]);
            let id = share::import(&app, &state.http, &root, &res.code).await?;
            new_id = Some(id.clone());
            let store = profiles::ProfileStore::open(&root);
            let p = store.get(&id)?;
            let n = std::fs::read_dir(store.dir(&id).join("mods")).map(|r| r.count()).unwrap_or(0);
            println!("imported: {} {} {} {:?} mods={} (same: {})", p.name, p.mc_version, p.loader, p.loader_version, n, n == res.count);
            Ok(())
        }
        .await;
        if let Some(id) = new_id {
            let _ = profiles::ProfileStore::open(&root).delete(&id, true);
        }
        let _ = std::fs::remove_dir_all(&src);
        match r {
            Ok(()) => println!("SELFTEST SHARE OK"),
            Err(e) => println!("SELFTEST SHARE FAILED: {e}"),
        }
        app.exit(0);
    });
}

/// Dev-only: light -> normal round trip on a throwaway Fabric profile folder.
#[cfg(debug_assertions)]
fn selftest_perf(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let dir = state.layout().await.root.join("selftest-perf");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("options.txt"), "version:4189\nrenderDistance:16\nfov:0.5\n");
        let list = |d: &std::path::Path| -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(d.join("mods"))
                .map(|r| r.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            v.sort();
            v
        };
        let r: AppResult<()> = async {
            // The "player" installs Mod Menu (+ deps) themselves.
            modrinth::install(&app, &state.http, &dir, "mod", "1.21.4", "fabric", "modmenu", None).await?;
            let user_mods = list(&dir);
            println!("player mods: {user_mods:?}");
            let hw = tokio::task::spawn_blocking(hardware::detect).await.unwrap();
            let cats = hardware::classify(&hw);
            println!("this PC: {hw:?}");
            println!("categories: {cats:?} -> ram {} MB", hardware::recommended_ram(hw.ram_mb));
            let weak = hardware::Categories { weak_gpu: true, weak_cpu: true, low_ram: true, slow_net: true, strong: false };
            let mods = hardware::plan_mods(&weak);
            let opts = hardware::plan_options(&weak);
            perf::apply(&app, &state.http, &dir, "1.21.4", "fabric", "light", &mods, &opts).await?;
            let light = list(&dir);
            println!("after light: {} mods; options: {}", light.len(), std::fs::read_to_string(dir.join("options.txt")).unwrap_or_default().replace('\n', " | "));
            perf::apply(&app, &state.http, &dir, "1.21.4", "fabric", "normal", &[], &[]).await?;
            let normal = list(&dir);
            println!("after normal: {normal:?}");
            println!("options now: {}", std::fs::read_to_string(dir.join("options.txt")).unwrap_or_default().replace('\n', " | "));
            println!("player mods kept exactly: {}", normal == user_mods);
            Ok(())
        }
        .await;
        match r {
            Ok(()) => println!("SELFTEST PERF OK"),
            Err(e) => println!("SELFTEST PERF FAILED: {e}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
        app.exit(0);
    });
}

/// Dev-only: modpack round trip (install from Modrinth, export, re-import, clean up).
#[cfg(debug_assertions)]
fn selftest_modpack(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let layout = state.layout().await;
        let _ = std::fs::create_dir_all(layout.tmp());
        let mut created = vec![];
        let r: AppResult<()> = async {
            let found = modrinth::search_modpacks(&state.http, "fabulously optimized", "relevance", 0).await?;
            let hit = found.hits.first().ok_or_else(|| AppError::Other("no modpack found".into()))?;
            println!("modpack: {} ({})", hit.title, hit.project_id);
            let id = modpack::import_from_modrinth(&app, &state.http, &layout.root, &layout.tmp(), &hit.project_id).await?;
            created.push(id.clone());
            let store = profiles::ProfileStore::open(&layout.root);
            let p = store.get(&id)?.clone();
            let dir = store.dir(&id);
            let mods = std::fs::read_dir(dir.join("mods")).map(|r| r.count()).unwrap_or(0);
            let has_config = dir.join("config").exists();
            println!("imported profile: {} | {} {} {:?} | mods={} config={}", p.name, p.mc_version, p.loader, p.loader_version, mods, has_config);

            let out = layout.tmp().join("selftest-export.mrpack");
            modpack::export(&state.http, &dir, &p.name, &p.mc_version, &p.loader, p.loader_version.as_deref(), &out).await?;
            println!("exported: {} bytes", std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0));
            let id2 = modpack::import(&app, &state.http, &layout.root, &out, "#3ec5e8").await?;
            created.push(id2.clone());
            let mods2 = std::fs::read_dir(profiles::ProfileStore::open(&layout.root).dir(&id2).join("mods")).map(|r| r.count()).unwrap_or(0);
            println!("re-imported mods={mods2} (same: {})", mods2 == mods);
            let _ = std::fs::remove_file(&out);
            Ok(())
        }
        .await;
        let mut store = profiles::ProfileStore::open(&layout.root);
        for id in created {
            let _ = store.delete(&id, true);
        }
        match r {
            Ok(()) => println!("SELFTEST MODPACK OK"),
            Err(e) => println!("SELFTEST MODPACK FAILED: {e}"),
        }
        app.exit(0);
    });
}

/// Dev-only: installs a version, builds the launch command (without starting the game) and exits.
#[cfg(debug_assertions)]
fn selftest(app: tauri::AppHandle, version: String) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let started = Instant::now();
        // "1.21.4" or "fabric:1.21.4" / "quilt:1.21.4"
        let (loader, mc) = version.split_once(':').unwrap_or(("vanilla", version.as_str()));
        let code = match install_with_loader(&app, &state, mc, loader, None, None).await {
            Ok(inst) => {
                let layout = state.layout().await;
                let player = launch::Player { name: "SelfTest".into(), uuid: "0".repeat(32), access_token: "REDACTED".into() };
                let opts = launch::LaunchOptions {
                    instance: "selftest".into(),
                    ram_mb: 2048,
                    extra_jvm_args: String::new(),
                    server: std::env::var("VIENTO_SELFTEST_SERVER").ok(),
                };
                match launch::build_command(&layout, &inst, &player, &opts) {
                    Ok((java, args, cwd)) => {
                        println!("SELFTEST OK in {:?}", started.elapsed());
                        println!("data dir: {}", layout.root.display());
                        println!("java: {} (exists: {})", java.display(), java.exists());
                        println!("cwd: {}", cwd.display());
                        println!("libraries on classpath: {}", inst.libs.classpath.len());
                        let missing: Vec<_> = inst.libs.classpath.iter().filter(|(_, p)| !p.exists()).collect();
                        println!("missing classpath files: {}", missing.len());
                        let shown: Vec<String> = args
                            .iter()
                            .map(|a| if a.len() > 160 { format!("{}...", &a[..160]) } else { a.clone() })
                            .collect();
                        println!("args: {}", shown.join(" | "));
                        if hud::supported(mc, loader) {
                            let d = layout.root.join("selftest-hud");
                            let _ = std::fs::remove_dir_all(&d);
                            match hud::ensure(&app, &state.http, &d, mc, loader, true, "normal").await {
                                Ok(()) => println!("hud jar: {} bytes", std::fs::metadata(d.join("mods/viento-hud.jar")).map(|m| m.len()).unwrap_or(0)),
                                Err(e) => println!("HUD ENSURE FAILED: {e}"),
                            }
                            for (ex, on) in [(&extras::EMOTES, true), (&extras::COSMETICS, true), (&extras::COSMETICS, false)] {
                                match extras::ensure(&app, &state.http, &d, mc, loader, ex, on).await {
                                    Ok(()) => {
                                        let files: Vec<String> = std::fs::read_dir(d.join("mods"))
                                            .map(|r| r.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
                                            .unwrap_or_default();
                                        println!("extra {} on={on}: mods = {files:?}", ex.key);
                                    }
                                    Err(e) => println!("EXTRA {} FAILED: {e}", ex.key),
                                }
                            }
                            let _ = std::fs::remove_dir_all(&d);
                        }
                        0
                    }
                    Err(e) => {
                        println!("SELFTEST BUILD FAILED: {e}");
                        1
                    }
                }
            }
            Err(e) => {
                println!("SELFTEST INSTALL FAILED: {e}");
                eprintln!("SELFTEST INSTALL FAILED: {e}");
                1
            }
        };
        app.exit(code);
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let config = app.path().app_config_dir()?;
            let app_data = app.path().app_data_dir()?;
            let accounts_path = config.join("accounts.json");
            let settings_path = config.join("settings.json");
            let loaded_settings = settings::load(&settings_path);
            download::set_limit_kbps(loaded_settings.download_limit_kbps);
            rpc::start(loaded_settings.discord_rpc);
            #[cfg(debug_assertions)]
            if let Some(k) = std::env::var("VIENTO_LIMIT_KBPS").ok().and_then(|v| v.parse().ok()) {
                download::set_limit_kbps(k);
            }
            let http = reqwest::Client::builder()
                .user_agent(concat!("yokedicibler/viento-client/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(Duration::from_secs(20))
                .timeout(Duration::from_secs(300))
                .build()?;
            app.manage(AppState {
                http,
                store: Mutex::new(accounts::load(&accounts_path)),
                settings: Mutex::new(loaded_settings),
                accounts_path,
                settings_path,
                app_data,
                sessions: Mutex::new(HashMap::new()),
                login_running: Mutex::new(false),
                install_running: Mutex::new(false),
                profiles_lock: Mutex::new(()),
                cf_http: curseforge::client(concat!("yokedicibler/viento-client/", env!("CARGO_PKG_VERSION"))),
            });
            // The window starts hidden (no white flash). Self-tests keep it hidden so
            // they never steal focus from other apps.
            let headless = cfg!(debug_assertions)
                && ["VIENTO_SELFTEST_INSTALL", "VIENTO_SELFTEST_MODRINTH", "VIENTO_SELFTEST_MODPACK", "VIENTO_SELFTEST_PERF", "VIENTO_SELFTEST_SHARE", "VIENTO_SELFTEST_BRIDGE", "VIENTO_SELFTEST_RPC", "VIENTO_SELFTEST_PLAN"]
                    .iter()
                    .any(|k| std::env::var(k).is_ok());
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_SCAN").is_ok() {
                // Read-only: lists what the importer finds, copies nothing.
                for f in importer::scan() {
                    println!("{} | {} | {} {} {:?} | ram {:?} | mods_only {}", f.source, f.name, f.mc, f.loader, f.loader_version, f.ram_mb, f.mods_only);
                }
                // Copy test into a throwaway data folder (the real Viento profiles are not touched).
                if let Some(f) = importer::scan().into_iter().find(|f| f.mods_only) {
                    let tmp = std::env::temp_dir().join(format!("viento-import-{}", profiles::new_id()));
                    match importer::import(&tmp, &f, &f.loader, None) {
                        Ok(id) => {
                            let n = std::fs::read_dir(tmp.join("instances").join(&id).join("mods")).map(|r| r.count()).unwrap_or(0);
                            let src_n = std::fs::read_dir(&f.game_dir).map(|r| r.count()).unwrap_or(0);
                            println!("import copy test: {} -> {} files (source {})", f.name, n, src_n);
                        }
                        Err(e) => println!("import copy test FAILED: {e}"),
                    }
                    let _ = std::fs::remove_dir_all(&tmp);
                }
                println!("SELFTEST SCAN DONE");
                std::process::exit(0);
            }
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_SHARE").is_ok() {
                selftest_share(app.handle().clone());
            }
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_PERF").is_ok() {
                selftest_perf(app.handle().clone());
            }
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_MODPACK").is_ok() {
                selftest_modpack(app.handle().clone());
            }
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_PLAN").is_ok() {
                selftest_plan(app.handle().clone());
            }
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_MODRINTH").is_ok() {
                selftest_modrinth(app.handle().clone());
            }
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_RPC").is_ok() {
                let h = app.handle().clone();
                std::thread::spawn(move || {
                    println!("SELFTEST RPC: {}", rpc::selftest());
                    h.exit(0);
                });
            }
            #[cfg(debug_assertions)]
            if std::env::var("VIENTO_SELFTEST_BRIDGE").is_ok() {
                selftest_bridge(app.handle().clone());
            }
            if !headless {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            #[cfg(debug_assertions)]
            if let Ok(ver) = std::env::var("VIENTO_SELFTEST_INSTALL") {
                selftest(app.handle().clone(), ver);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_accounts,
            login_microsoft,
            refresh_account,
            remove_account,
            set_active_account,
            get_settings,
            save_settings,
            list_versions,
            list_profiles,
            create_profile,
            update_profile,
            delete_profile,
            duplicate_profile,
            open_profile_folder,
            install_profile,
            set_performance_mode,
            scan_hardware,
            texture_data_url,
            add_local_files,
            optimization_plan,
            set_optimization,
            hud_supported,
            get_news,
            skin_profile,
            skin_upload,
            skin_reset,
            cape_set,
            save_skin_png,
            list_servers,
            add_server,
            remove_server,
            ping_server,
            list_world_details,
            list_backups,
            backup_world,
            list_loader_versions,
            mr_search,
            bridge_info,
            list_screenshots,
            delete_screenshot,
            reveal_screenshot,
            list_worlds,
            create_share_code,
            import_share_code,
            scan_launchers,
            import_found,
            mr_versions,
            mr_install,
            list_content,
            set_content_enabled,
            remove_content,
            update_content,
            latest_crash_report,
            analyze_crash,
            modlist_changes,
            invite_status,
            invite_activate,
            viento_account_get,
            viento_account_save,
            viento_account_delete,
            viento_shader_status,
            install_viento_shader,
            activate_viento_shader,
            modlist_history,
            list_crash_reports,
            crash_fix,
            mr_plan,
            transfer_preview,
            copy_content,
            open_path,
            mr_search_modpacks,
            mr_install_modpack,
            import_mrpack,
            export_mrpack,
            cf_available,
            cf_search,
            cf_install,
            launch_game
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
