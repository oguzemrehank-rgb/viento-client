// Viento Client - Rust backend entry point.

mod accounts;
mod auth;
mod download;
mod dpapi;
mod error;
mod launch;
mod loaders;
mod mojang;
mod profiles;
mod settings;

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
    *state.settings.lock().await = settings;
    Ok(settings_view(&state).await)
}

// ------------------------------------------------------------ versions / install / launch

#[tauri::command]
async fn list_versions(state: State<'_, AppState>, include_snapshots: bool) -> AppResult<Vec<mojang::ManifestVersion>> {
    let all = mojang::version_list(&state.http).await?;
    Ok(all.into_iter().filter(|v| v.kind == "release" || (include_snapshots && v.kind == "snapshot")).collect())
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
        other => Err(AppError::Other(format!("loader '{other}' is not supported yet"))),
    }
}

#[tauri::command]
async fn list_loader_versions(state: State<'_, AppState>, loader: String, mc: String) -> AppResult<Vec<loaders::LoaderVersion>> {
    loaders::list_versions(&state.http, &loader, &mc).await
}

#[tauri::command]
async fn install_profile(app: tauri::AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    let p = state.profiles().await.get(&id)?.clone();
    install_profile_inner(&app, &state, &p).await.map(|_| ())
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
async fn launch_game(app: tauri::AppHandle, state: State<'_, AppState>, id: String) -> AppResult<u32> {
    let p = state.profiles().await.get(&id)?.clone();
    // Sign-in and ownership check come first: no game without a verified account.
    let player = active_player(&app, &state).await?;
    let installed = install_profile_inner(&app, &state, &p).await?;
    let layout = state.layout().await;
    let s = state.settings.lock().await.clone();
    let opts = launch::LaunchOptions {
        instance: p.id.clone(),
        ram_mb: p.ram_mb.unwrap_or(s.ram_mb),
        extra_jvm_args: s.extra_jvm_args,
    };
    let (java, args, cwd) = launch::build_command(&layout, &installed, &player, &opts)?;
    let pid = launch::spawn(app, java, args, cwd)?;
    let _g = state.profiles_lock.lock().await;
    state.profiles().await.touch_played(&p.id)?;
    Ok(pid)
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
                let opts = launch::LaunchOptions { instance: "selftest".into(), ram_mb: 2048, extra_jvm_args: String::new() };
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
        .setup(|app| {
            let config = app.path().app_config_dir()?;
            let app_data = app.path().app_data_dir()?;
            let accounts_path = config.join("accounts.json");
            let settings_path = config.join("settings.json");
            let loaded_settings = settings::load(&settings_path);
            download::set_limit_kbps(loaded_settings.download_limit_kbps);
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
            });
            // The window starts hidden (no white flash). Self-tests keep it hidden so
            // they never steal focus from other apps.
            let headless = cfg!(debug_assertions) && std::env::var("VIENTO_SELFTEST_INSTALL").is_ok();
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
            list_loader_versions,
            launch_game
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
