// Viento Client - Rust backend entry point.

mod accounts;
mod auth;
mod dpapi;
mod error;

use accounts::{AccountView, Store};
use error::{AppError, AppResult};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{Manager, State};
use tokio::sync::Mutex;

/// Minecraft session kept in memory only (never written to disk).
#[allow(dead_code)]
struct Session {
    access_token: String,
    expires_at: Instant,
}

struct AppState {
    http: reqwest::Client,
    accounts_path: PathBuf,
    store: Mutex<Store>,
    sessions: Mutex<HashMap<String, Session>>,
    login_running: Mutex<bool>,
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

#[tauri::command]
async fn list_accounts(state: State<'_, AppState>) -> AppResult<Vec<AccountView>> {
    Ok(state.store.lock().await.views())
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
        let mut store = state.store.lock().await;
        store.upsert(&mc.uuid, &mc.name, mc.skin_url.clone(), &ms.refresh_token)?;
        accounts::save(&state.accounts_path, &store)?;
        state.sessions.lock().await.insert(
            mc.uuid.clone(),
            Session {
                access_token: mc.access_token,
                expires_at: Instant::now() + Duration::from_secs(mc.expires_in.saturating_sub(60)),
            },
        );
        let view = store.views().into_iter().find(|v| v.uuid == mc.uuid).unwrap();
        Ok::<_, AppError>(view)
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
    let mut store = state.store.lock().await;
    store.upsert(&mc.uuid, &mc.name, mc.skin_url.clone(), &ms.refresh_token)?;
    accounts::save(&state.accounts_path, &store)?;
    state.sessions.lock().await.insert(
        mc.uuid.clone(),
        Session {
            access_token: mc.access_token,
            expires_at: Instant::now() + Duration::from_secs(mc.expires_in.saturating_sub(60)),
        },
    );
    Ok(store.views().into_iter().find(|v| v.uuid == mc.uuid).unwrap())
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            let accounts_path = dir.join("accounts.json");
            let http = reqwest::Client::builder()
                .user_agent(concat!("yokedicibler/viento-client/", env!("CARGO_PKG_VERSION")))
                .timeout(Duration::from_secs(30))
                .build()?;
            app.manage(AppState {
                http,
                store: Mutex::new(accounts::load(&accounts_path)),
                accounts_path,
                sessions: Mutex::new(HashMap::new()),
                login_running: Mutex::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_accounts,
            login_microsoft,
            refresh_account,
            remove_account,
            set_active_account
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
