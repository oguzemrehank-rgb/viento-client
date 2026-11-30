// NeoForge and Forge: the official installer is run headless (--install-client <data dir>).
// It writes versions/<id>/<id>.json and libraries/ in the standard layout, which we then merge
// with the vanilla version (inheritsFrom), like Fabric/Quilt.

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use crate::loaders::LoaderVersion;
use crate::mojang::{Arguments, Installed, Layout, Library};
use reqwest::Client;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::AppHandle;

const NEO_API: &str = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const NEO_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const FORGE_META: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";

/// NeoForge versions are "<minor>.<patch>.<build>" for "1.<minor>.<patch>" (1.21 -> "21.0.x"),
/// and "<year>.<drop>.<build>" for the new 26.x scheme.
fn neo_prefix(mc: &str) -> String {
    if let Some(rest) = mc.strip_prefix("1.") {
        let parts: Vec<&str> = rest.split('.').collect();
        match parts.as_slice() {
            [minor] => format!("{minor}.0."),
            [minor, patch, ..] => format!("{minor}.{patch}."),
            _ => format!("{rest}."),
        }
    } else {
        format!("{mc}.")
    }
}

#[derive(Deserialize)]
struct NeoVersions {
    versions: Vec<String>,
}

pub async fn list_versions(http: &Client, loader: &str, mc: &str) -> AppResult<Vec<LoaderVersion>> {
    let mut out: Vec<LoaderVersion> = match loader {
        "neoforge" => {
            let v: NeoVersions = http.get(NEO_API).send().await?.error_for_status()?.json().await?;
            let prefix = neo_prefix(mc);
            v.versions
                .into_iter()
                .filter(|x| x.starts_with(&prefix))
                .map(|x| LoaderVersion { stable: !x.contains("beta") && !x.contains("alpha"), version: x })
                .collect()
        }
        "forge" => {
            let xml = http.get(FORGE_META).send().await?.error_for_status()?.text().await?;
            let prefix = format!("{mc}-");
            xml.split("<version>")
                .skip(1)
                .filter_map(|s| s.split("</version>").next())
                .filter(|v| v.starts_with(&prefix))
                .map(|v| LoaderVersion { version: v[prefix.len()..].to_string(), stable: true })
                .collect()
        }
        _ => return Err(AppError::Other(format!("unsupported loader {loader}"))),
    };
    out.reverse(); // newest first
    Ok(out)
}

pub async fn latest_stable(http: &Client, loader: &str, mc: &str) -> AppResult<String> {
    if loader == "forge" {
        // Forge's own "recommended" (else "latest") build for this Minecraft version.
        #[derive(Deserialize)]
        struct Promos {
            promos: std::collections::HashMap<String, String>,
        }
        if let Ok(r) = http.get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json").send().await {
            if let Ok(p) = r.json::<Promos>().await {
                let list = list_versions(http, loader, mc).await.unwrap_or_default();
                for key in [format!("{mc}-recommended"), format!("{mc}-latest")] {
                    if let Some(short) = p.promos.get(&key) {
                        // Old versions carry a branch suffix in maven (e.g. "11.15.1.2318-1.8.9").
                        if let Some(full) = list.iter().find(|v| v.version == *short || v.version.starts_with(&format!("{short}-"))) {
                            return Ok(full.version.clone());
                        }
                    }
                }
            }
        }
    }
    let list = list_versions(http, loader, mc).await?;
    list.iter()
        .find(|v| v.stable)
        .or_else(|| list.first())
        .map(|v| v.version.clone())
        .ok_or_else(|| AppError::Other(format!("{loader} does not support Minecraft {mc}")))
}

/// Version id the installer writes.
fn version_id(loader: &str, mc: &str, v: &str) -> String {
    match loader {
        "neoforge" => format!("neoforge-{v}"),
        _ => format!("{mc}-forge-{v}"),
    }
}

fn installer_url(loader: &str, mc: &str, v: &str) -> String {
    match loader {
        "neoforge" => format!("{NEO_MAVEN}/{v}/neoforge-{v}-installer.jar"),
        _ => format!("{FORGE_MAVEN}/{mc}-{v}/forge-{mc}-{v}-installer.jar"),
    }
}

#[derive(Deserialize)]
struct ChildVersion {
    id: String,
    #[serde(rename = "mainClass")]
    main_class: String,
    #[serde(default)]
    arguments: Option<Arguments>,
    #[serde(default)]
    libraries: Vec<Library>,
}

/// group:artifact[:classifier] - same library in another version.
fn lib_key(name: &str) -> String {
    let p: Vec<&str> = name.split(':').collect();
    match p.len() {
        0..=2 => name.to_string(),
        3 => format!("{}:{}", p[0], p[1]),
        _ => format!("{}:{}:{}", p[0], p[1], p[3]),
    }
}

/// Runs the official installer once (skipped when the version is already installed).
async fn run_installer(app: &AppHandle, http: &Client, layout: &Layout, java: &Path, loader: &str, mc: &str, v: &str) -> AppResult<()> {
    let id = version_id(loader, mc, v);
    if layout.version_json(&id).is_file() {
        return Ok(());
    }
    download::emit(app, "loader", 0, 1);
    let url = installer_url(loader, mc, v);
    // Integrity: the maven publishes a .sha1 next to every file.
    let sha1 = http
        .get(format!("{url}.sha1"))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?
        .split_whitespace()
        .next()
        .map(|s| s.to_lowercase());
    let tmp = layout.tmp();
    std::fs::create_dir_all(&tmp).map_err(|e| AppError::Storage(e.to_string()))?;
    let jar = tmp.join(format!("{id}-installer.jar"));
    download::run(app, http, "loader", vec![Job { url, path: jar.clone(), sha1, size: None }]).await?;

    // The installer expects a launcher_profiles.json in the target folder.
    let lp = layout.root.join("launcher_profiles.json");
    if !lp.exists() {
        std::fs::write(&lp, "{\"profiles\":{}}").map_err(|e| AppError::Storage(e.to_string()))?;
    }
    let mut cmd = tokio::process::Command::new(java.with_file_name("java.exe"));
    cmd.arg("-jar")
        .arg(&jar)
        .arg("--installClient") // Forge only knows this spelling; NeoForge accepts both
        .arg(&layout.root)
        .current_dir(&tmp)
        .env(
            "JAVA_TOOL_OPTIONS",
            format!(
                "-Djava.io.tmpdir={} -Duser.language=en -Duser.country=US -Dfile.encoding=UTF-8 -Djava.awt.headless=true",
                tmp.display()
            ),
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let out = cmd.output().await.map_err(|e| AppError::Other(format!("cannot run {loader} installer: {e}")))?;
    let _ = std::fs::remove_file(&jar);
    let _ = std::fs::remove_file(tmp.join(format!("{id}-installer.jar.log")));
    if !out.status.success() || !layout.version_json(&id).is_file() {
        let log = String::from_utf8_lossy(&out.stdout);
        let tail: Vec<&str> = log.lines().rev().take(6).collect();
        return Err(AppError::Other(format!(
            "{loader} installer failed: {}",
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
        )));
    }
    Ok(())
}

/// Minecraft versions whose Forge uses the old installer (no CLI): we unpack it ourselves.
pub const LEGACY_FORGE: &[&str] = &["1.8.9"];

#[derive(Deserialize)]
struct LegacyProfile {
    install: LegacyInstall,
    #[serde(rename = "versionInfo")]
    version_info: serde_json::Value,
}
#[derive(Deserialize)]
struct LegacyInstall {
    path: String,
    #[serde(rename = "filePath")]
    file_path: String,
}
#[derive(Deserialize)]
struct LegacyLib {
    name: String,
    url: Option<String>,
    clientreq: Option<bool>,
}

fn maven_rel(name: &str) -> String {
    let p: Vec<&str> = name.split(':').collect();
    let classifier = p.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    format!("{}/{}/{}/{}-{}{}.jar", p[0].replace('.', "/"), p[1], p[2], p[1], p[2], classifier)
}

/// Old Forge (1.8.9): unpack install_profile.json + universal jar from the installer, download
/// the libraries and launch through LaunchWrapper with the legacy argument string.
async fn apply_legacy(app: &AppHandle, http: &Client, layout: &Layout, v: &str, mut inst: Installed) -> AppResult<Installed> {
    let mc = inst.version.id.clone();
    download::emit(app, "loader", 0, 1);
    let url = installer_url("forge", &mc, v);
    let tmp = layout.tmp();
    std::fs::create_dir_all(&tmp).map_err(|e| AppError::Storage(e.to_string()))?;
    let jar = tmp.join(format!("forge-{mc}-{v}-installer.jar"));
    download::run(app, http, "loader", vec![Job { url, path: jar.clone(), sha1: None, size: None }]).await?;

    let file = std::fs::File::open(&jar).map_err(|e| AppError::Storage(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| AppError::Other(format!("bad Forge installer: {e}")))?;
    let profile: LegacyProfile = {
        let mut s = String::new();
        std::io::Read::read_to_string(
            &mut zip.by_name("install_profile.json").map_err(|_| AppError::Other("install_profile.json missing".into()))?,
            &mut s,
        )
        .map_err(|e| AppError::Other(e.to_string()))?;
        serde_json::from_str(&s).map_err(|e| AppError::Other(format!("install_profile.json: {e}")))?
    };
    // The universal jar is the Forge library itself.
    let forge_jar = layout.libraries().join(maven_rel(&profile.install.path));
    if !forge_jar.is_file() {
        let mut entry = zip.by_name(&profile.install.file_path).map_err(|_| AppError::Other("universal jar missing".into()))?;
        std::fs::create_dir_all(forge_jar.parent().unwrap()).map_err(|e| AppError::Storage(e.to_string()))?;
        let mut out = std::fs::File::create(&forge_jar).map_err(|e| AppError::Storage(e.to_string()))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| AppError::Storage(e.to_string()))?;
    }
    drop(zip);
    let _ = std::fs::remove_file(&jar);

    let info = profile.version_info;
    let id = info["id"].as_str().unwrap_or_default().to_string();
    let dir = layout.versions().join(&id);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{id}.json")), serde_json::to_vec_pretty(&info).unwrap_or_default());

    let libs: Vec<LegacyLib> = serde_json::from_value(info["libraries"].clone()).unwrap_or_default();
    let mut jobs = vec![];
    let mut forge_libs: Vec<(String, PathBuf)> = vec![];
    for l in libs.iter().filter(|l| l.clientreq != Some(false)) {
        let rel = maven_rel(&l.name);
        let path = layout.libraries().join(&rel);
        if l.name != profile.install.path {
            let base = l.url.clone().unwrap_or_else(|| "https://libraries.minecraft.net/".into());
            jobs.push(Job { url: format!("{}/{}", base.trim_end_matches('/'), rel), path: path.clone(), sha1: None, size: None });
        }
        forge_libs.push((l.name.clone(), path));
    }
    download::run(app, http, "loader", jobs).await?;

    let keys: Vec<String> = forge_libs.iter().map(|(n, _)| lib_key(n)).collect();
    let mut classpath = forge_libs;
    for (name, path) in inst.libs.classpath.drain(..) {
        if !keys.contains(&lib_key(&name)) {
            classpath.push((name, path));
        }
    }
    inst.libs.classpath = classpath;
    inst.version.main_class = info["mainClass"].as_str().unwrap_or("net.minecraft.launchwrapper.Launch").to_string();
    inst.version.minecraft_arguments = info["minecraftArguments"].as_str().map(String::from);
    inst.version.arguments = None;
    inst.launch_id = id;
    download::emit(app, "done", 1, 1);
    Ok(inst)
}

/// Installs NeoForge/Forge on top of an installed vanilla version and merges the two.
pub async fn apply(app: &AppHandle, http: &Client, layout: &Layout, loader: &str, v: &str, inst: Installed) -> AppResult<Installed> {
    if loader == "forge" && LEGACY_FORGE.contains(&inst.version.id.as_str()) {
        return apply_legacy(app, http, layout, v, inst).await;
    }
    apply_modern(app, http, layout, loader, v, inst).await
}

async fn apply_modern(app: &AppHandle, http: &Client, layout: &Layout, loader: &str, v: &str, mut inst: Installed) -> AppResult<Installed> {
    let mc = inst.version.id.clone();
    run_installer(app, http, layout, &inst.java, loader, &mc, v).await?;

    let id = version_id(loader, &mc, v);
    let raw = std::fs::read_to_string(layout.version_json(&id)).map_err(|e| AppError::Storage(e.to_string()))?;
    let child: ChildVersion = serde_json::from_str(&raw).map_err(|e| AppError::Other(format!("{id}.json: {e}")))?;

    // Verify/repair child libraries (normally already present after the installer).
    let mut jobs = vec![];
    let mut child_libs: Vec<(String, PathBuf)> = vec![];
    for lib in &child.libraries {
        let Some(a) = &lib.downloads.artifact else { continue };
        let Some(rel) = &a.path else { continue };
        let path = layout.libraries().join(rel);
        if child_libs.iter().any(|(_, p)| p == &path) {
            continue; // installers sometimes list a library twice
        }
        if !a.url.is_empty() {
            jobs.push(Job { url: a.url.clone(), path: path.clone(), sha1: Some(a.sha1.clone()), size: Some(a.size) });
        }
        child_libs.push((lib.name.clone(), path));
    }
    download::run(app, http, "loader", jobs).await?;

    // Child libraries first; vanilla ones only if the child does not ship the same library.
    let keys: Vec<String> = child_libs.iter().map(|(n, _)| lib_key(n)).collect();
    let mut classpath = child_libs;
    for (name, path) in inst.libs.classpath.drain(..) {
        if !keys.contains(&lib_key(&name)) {
            classpath.push((name, path));
        }
    }
    inst.libs.classpath = classpath;
    // NeoForge/Forge load a patched client from libraries; the vanilla jar must not be added.
    inst.skip_client_jar = true;
    inst.version.main_class = child.main_class;
    if let Some(extra) = child.arguments {
        let args = inst.version.arguments.get_or_insert_with(|| Arguments { game: vec![], jvm: vec![] });
        args.jvm.extend(extra.jvm.into_iter());
        args.game.extend(extra.game);
    }
    inst.launch_id = child.id;
    download::emit(app, "done", 1, 1);
    Ok(inst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_and_keys() {
        assert_eq!(neo_prefix("1.21.4"), "21.4.");
        assert_eq!(neo_prefix("1.21"), "21.0.");
        assert_eq!(neo_prefix("1.20.1"), "20.1.");
        assert_eq!(neo_prefix("26.3"), "26.3.");
        assert_eq!(lib_key("org.lwjgl:lwjgl:3.3.3"), "org.lwjgl:lwjgl");
        assert_eq!(lib_key("org.lwjgl:lwjgl:3.3.3:natives-windows"), "org.lwjgl:lwjgl:natives-windows");
        assert_eq!(version_id("neoforge", "1.21.4", "21.4.161"), "neoforge-21.4.161");
        assert_eq!(version_id("forge", "1.21.4", "54.1.0"), "1.21.4-forge-54.1.0");
    }
}
