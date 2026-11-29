// Viento Client - Rust backend entry point.
// Phase 1: only app info; auth, downloads and launching come in later phases.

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
