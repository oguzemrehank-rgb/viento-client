// Fabric and Quilt: their meta servers return a small version JSON that "inherits" from
// the vanilla version and adds libraries, a main class and extra arguments.

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use crate::mojang::{Arg, Arguments, Installed, Layout};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

#[derive(Serialize, Clone)]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

#[derive(Deserialize)]
struct MetaEntry {
    loader: MetaLoader,
}
#[derive(Deserialize)]
struct MetaLoader {
    version: String,
    #[serde(default)]
    stable: Option<bool>,
}

#[derive(Deserialize, Serialize)]
struct LoaderProfile {
    id: String,
    #[serde(rename = "mainClass")]
    main_class: String,
    #[serde(default)]
    arguments: Option<LoaderArgs>,
    libraries: Vec<MavenLib>,
}
#[derive(Deserialize, Serialize, Default)]
struct LoaderArgs {
    #[serde(default)]
    game: Vec<String>,
    #[serde(default)]
    jvm: Vec<String>,
}
#[derive(Deserialize, Serialize)]
struct MavenLib {
    name: String,
    url: Option<String>,
    sha1: Option<String>,
    size: Option<u64>,
}

fn meta_base(loader: &str) -> AppResult<&'static str> {
    match loader {
        "fabric" => Ok("https://meta.fabricmc.net/v2"),
        "quilt" => Ok("https://meta.quiltmc.org/v3"),
        _ => Err(AppError::Other(format!("unsupported loader {loader}"))),
    }
}

/// Newest first. Quilt has no "stable" flag: versions without "beta"/"pre" count as stable.
pub async fn list_versions(http: &Client, loader: &str, mc: &str) -> AppResult<Vec<LoaderVersion>> {
    let url = format!("{}/versions/loader/{mc}", meta_base(loader)?);
    let entries: Vec<MetaEntry> = http.get(url).send().await?.error_for_status()?.json().await?;
    Ok(entries
        .into_iter()
        .map(|e| {
            let stable = e
                .loader
                .stable
                .unwrap_or_else(|| !(e.loader.version.contains("beta") || e.loader.version.contains("pre")));
            LoaderVersion { version: e.loader.version, stable }
        })
        .collect())
}

pub async fn latest_stable(http: &Client, loader: &str, mc: &str) -> AppResult<String> {
    let list = list_versions(http, loader, mc).await?;
    list.iter()
        .find(|v| v.stable)
        .or_else(|| list.first())
        .map(|v| v.version.clone())
        .ok_or_else(|| AppError::Other(format!("{loader} does not support Minecraft {mc}")))
}

/// group:artifact (without version/classifier), used to replace vanilla libraries
/// that the loader ships in a newer version (e.g. ASM).
pub fn lib_key(name: &str) -> String {
    let mut p = name.split(':');
    format!("{}:{}", p.next().unwrap_or(""), p.next().unwrap_or(""))
}

fn maven_path(name: &str) -> String {
    let parts: Vec<&str> = name.split(':').collect();
    let (group, artifact, version) = (parts[0].replace('.', "/"), parts[1], parts[2]);
    let classifier = parts.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.jar")
}

/// Downloads the loader and patches an installed vanilla version in place.
pub async fn apply(
    app: &AppHandle,
    http: &Client,
    layout: &Layout,
    loader: &str,
    loader_version: &str,
    mut inst: Installed,
) -> AppResult<Installed> {
    let mc = inst.version.id.clone();
    let url = format!("{}/versions/loader/{mc}/{loader_version}/profile/json", meta_base(loader)?);

    download::emit(app, "loader", 0, 1);
    let profile: LoaderProfile = http.get(url).send().await?.error_for_status()?.json().await?;
    // Keep a copy next to the vanilla versions (useful for debugging and offline repairs).
    let dir = layout.versions().join(&profile.id);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{}.json", profile.id)), serde_json::to_vec_pretty(&profile).unwrap_or_default());

    let mut jobs = vec![];
    let mut loader_libs = vec![];
    for lib in &profile.libraries {
        let base = lib.url.clone().unwrap_or_else(|| "https://maven.fabricmc.net/".into());
        let rel = maven_path(&lib.name);
        let path = layout.libraries().join(&rel);
        jobs.push(Job {
            url: format!("{}/{}", base.trim_end_matches('/'), rel),
            path: path.clone(),
            sha1: lib.sha1.clone(),
            size: lib.size,
        });
        loader_libs.push((lib.name.clone(), path));
    }
    download::run(app, http, "loader", jobs).await?;

    // Loader libraries go first and replace vanilla ones with the same group:artifact.
    let keys: Vec<String> = loader_libs.iter().map(|(n, _)| lib_key(n)).collect();
    let mut classpath: Vec<(String, std::path::PathBuf)> = loader_libs;
    for (name, path) in inst.libs.classpath.drain(..) {
        if !keys.contains(&lib_key(&name)) {
            classpath.push((name, path));
        }
    }
    inst.libs.classpath = classpath;

    inst.version.main_class = profile.main_class;
    let extra = profile.arguments.unwrap_or_default();
    let args = inst.version.arguments.get_or_insert_with(|| Arguments { game: vec![], jvm: vec![] });
    args.jvm.extend(extra.jvm.into_iter().map(Arg::Plain));
    args.game.extend(extra.game.into_iter().map(Arg::Plain));
    inst.launch_id = profile.id;

    download::emit(app, "done", 1, 1);
    Ok(inst)
}
