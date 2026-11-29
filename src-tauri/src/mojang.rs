// Vanilla install from Mojang's official servers:
// version manifest -> version JSON -> client jar, libraries, natives, assets, log config, Java runtime.
// Nothing from the game is bundled with Viento.

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

const VERSION_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const JAVA_MANIFEST: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const ASSET_BASE: &str = "https://resources.download.minecraft.net";

// ------------------------------------------------------------ data layout

pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn versions(&self) -> PathBuf { self.root.join("versions") }
    pub fn version_json(&self, id: &str) -> PathBuf { self.versions().join(id).join(format!("{id}.json")) }
    pub fn version_jar(&self, id: &str) -> PathBuf { self.versions().join(id).join(format!("{id}.jar")) }
    pub fn libraries(&self) -> PathBuf { self.root.join("libraries") }
    pub fn assets(&self) -> PathBuf { self.root.join("assets") }
    pub fn runtimes(&self) -> PathBuf { self.root.join("runtimes") }
    pub fn natives(&self, id: &str) -> PathBuf { self.root.join("natives").join(id) }
    pub fn instance(&self, name: &str) -> PathBuf { self.root.join("instances").join(name) }
    pub fn tmp(&self) -> PathBuf { self.root.join("tmp") }
}

// ------------------------------------------------------------ manifest

#[derive(Deserialize, Serialize, Clone)]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
}

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<ManifestVersion>,
}

pub async fn version_list(http: &Client) -> AppResult<Vec<ManifestVersion>> {
    let m: Manifest = http.get(VERSION_MANIFEST).send().await?.error_for_status()?.json().await?;
    Ok(m.versions)
}

// ------------------------------------------------------------ version JSON

#[derive(Deserialize, Clone)]
pub struct Download {
    pub sha1: String,
    pub size: u64,
    pub url: String,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Os {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Rule {
    pub action: String,
    pub os: Option<Os>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Deserialize, Clone, Default)]
pub struct LibDownloads {
    pub artifact: Option<Download>,
    #[serde(default)]
    pub classifiers: HashMap<String, Download>,
}

#[derive(Deserialize, Clone)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Deserialize, Clone)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: LibDownloads,
    pub rules: Option<Vec<Rule>>,
    pub natives: Option<HashMap<String, String>>,
    pub extract: Option<Extract>,
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum Arg {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize, Clone)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Arg>,
    #[serde(default)]
    pub jvm: Vec<Arg>,
}

#[derive(Deserialize, Clone)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Deserialize, Clone)]
pub struct JavaVersion {
    pub component: String,
    #[serde(rename = "majorVersion")]
    #[allow(dead_code)]
    pub major: u32,
}

#[derive(Deserialize, Clone)]
pub struct LoggingFile {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Deserialize, Clone)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Deserialize, Clone)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Deserialize, Clone)]
pub struct VersionDownloads {
    pub client: Download,
}

#[derive(Deserialize, Clone)]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    pub arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(rename = "assetIndex")]
    pub asset_index: AssetIndexRef,
    pub downloads: VersionDownloads,
    pub libraries: Vec<Library>,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaVersion>,
    pub logging: Option<Logging>,
}

// ------------------------------------------------------------ rules (Windows x64)

pub fn rule_matches(r: &Rule, features: &HashMap<&str, bool>) -> bool {
    if let Some(os) = &r.os {
        if let Some(name) = &os.name {
            if name != "windows" {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            if arch != "x86_64" && arch != "x64" {
                return false;
            }
        }
    }
    if let Some(f) = &r.features {
        for (k, v) in f {
            if features.get(k.as_str()).copied().unwrap_or(false) != *v {
                return false;
            }
        }
    }
    true
}

pub fn rules_allow(rules: &Option<Vec<Rule>>, features: &HashMap<&str, bool>) -> bool {
    match rules {
        None => true,
        Some(rs) => {
            let mut allow = false;
            for r in rs {
                if rule_matches(r, features) {
                    allow = r.action == "allow";
                }
            }
            allow
        }
    }
}

/// Natives built for other CPU types (we run on Windows x64).
fn foreign_arch(lib: &Library) -> bool {
    lib.name.ends_with(":natives-windows-arm64") || lib.name.ends_with(":natives-windows-x86")
}

/// Maven-style path for libraries that have no explicit download path.
fn maven_path(name: &str) -> String {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return name.replace(':', "/");
    }
    let (group, artifact, version) = (parts[0].replace('.', "/"), parts[1], parts[2]);
    let classifier = parts.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.jar")
}

pub struct ResolvedLibs {
    /// (maven name, jar) for the classpath, in order.
    pub classpath: Vec<(String, PathBuf)>,
    /// Legacy native jars to extract: (jar, exclude prefixes).
    pub natives: Vec<(PathBuf, Vec<String>)>,
    pub jobs: Vec<Job>,
}

pub fn resolve_libraries(v: &VersionJson, layout: &Layout) -> ResolvedLibs {
    let features = HashMap::new();
    let mut out = ResolvedLibs { classpath: vec![], natives: vec![], jobs: vec![] };
    for lib in &v.libraries {
        if !rules_allow(&lib.rules, &features) || foreign_arch(lib) {
            continue;
        }
        if let Some(a) = &lib.downloads.artifact {
            let rel = a.path.clone().unwrap_or_else(|| maven_path(&lib.name));
            let path = layout.libraries().join(rel);
            out.jobs.push(Job { url: a.url.clone(), path: path.clone(), sha1: Some(a.sha1.clone()), size: Some(a.size) });
            if !out.classpath.iter().any(|(_, p)| p == &path) {
                out.classpath.push((lib.name.clone(), path));
            }
        }
        // Old-style natives (pre-1.19): separate classifier jar that must be extracted.
        if let Some(n) = &lib.natives {
            if let Some(cls) = n.get("windows") {
                let cls = cls.replace("${arch}", "64");
                if let Some(d) = lib.downloads.classifiers.get(&cls) {
                    let rel = d.path.clone().unwrap_or_else(|| maven_path(&format!("{}:{cls}", lib.name)));
                    let path = layout.libraries().join(rel);
                    out.jobs.push(Job { url: d.url.clone(), path: path.clone(), sha1: Some(d.sha1.clone()), size: Some(d.size) });
                    let excl = lib.extract.as_ref().map(|e| e.exclude.clone()).unwrap_or_default();
                    out.natives.push((path, excl));
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------ assets

#[derive(Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

#[derive(Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
}

// ------------------------------------------------------------ Java runtime

#[derive(Deserialize)]
struct RuntimeEntry {
    manifest: RuntimeManifestRef,
}
#[derive(Deserialize)]
struct RuntimeManifestRef {
    url: String,
}
#[derive(Deserialize)]
struct RuntimeFiles {
    files: HashMap<String, RuntimeFile>,
}
#[derive(Deserialize)]
struct RuntimeFile {
    #[serde(rename = "type")]
    kind: String,
    downloads: Option<RuntimeDownloads>,
}
#[derive(Deserialize)]
struct RuntimeDownloads {
    raw: Download,
}

pub fn java_exe(layout: &Layout, component: &str) -> PathBuf {
    layout.runtimes().join(component).join("bin").join("javaw.exe")
}

async fn install_java(app: &AppHandle, http: &Client, layout: &Layout, component: &str) -> AppResult<PathBuf> {
    let all: HashMap<String, HashMap<String, Vec<RuntimeEntry>>> =
        http.get(JAVA_MANIFEST).send().await?.error_for_status()?.json().await?;
    let entry = all
        .get("windows-x64")
        .and_then(|m| m.get(component))
        .and_then(|v| v.first())
        .ok_or_else(|| AppError::Other(format!("no Java runtime '{component}' for windows-x64")))?;
    let files: RuntimeFiles = http.get(&entry.manifest.url).send().await?.error_for_status()?.json().await?;
    let base = layout.runtimes().join(component);
    let jobs: Vec<Job> = files
        .files
        .iter()
        .filter(|(_, f)| f.kind == "file")
        .filter_map(|(p, f)| {
            f.downloads.as_ref().map(|d| Job {
                url: d.raw.url.clone(),
                path: base.join(p),
                sha1: Some(d.raw.sha1.clone()),
                size: Some(d.raw.size),
            })
        })
        .collect();
    download::run(app, http, "java", jobs).await?;
    Ok(java_exe(layout, component))
}

// ------------------------------------------------------------ install

pub struct Installed {
    /// Id passed as --version (vanilla id, or the loader profile id).
    pub launch_id: String,
    /// NeoForge/Forge use a patched client from libraries instead of the vanilla jar.
    pub skip_client_jar: bool,
    pub version: VersionJson,
    pub java: PathBuf,
    pub libs: ResolvedLibs,
}

fn extract_natives(natives: &[(PathBuf, Vec<String>)], dest: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dest).map_err(|e| AppError::Storage(e.to_string()))?;
    for (jar, exclude) in natives {
        let f = std::fs::File::open(jar).map_err(|e| AppError::Storage(e.to_string()))?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| AppError::Storage(e.to_string()))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| AppError::Storage(e.to_string()))?;
            let name = entry.name().to_string();
            if entry.is_dir() || exclude.iter().any(|x| name.starts_with(x)) {
                continue;
            }
            let Some(safe) = entry.enclosed_name() else { continue };
            let out = dest.join(safe);
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p).map_err(|e| AppError::Storage(e.to_string()))?;
            }
            let mut w = std::fs::File::create(&out).map_err(|e| AppError::Storage(e.to_string()))?;
            std::io::copy(&mut entry, &mut w).map_err(|e| AppError::Storage(e.to_string()))?;
        }
    }
    Ok(())
}

/// Installs (or repairs) a vanilla version. Safe to call again: valid files are skipped.
pub async fn install_version(app: &AppHandle, http: &Client, layout: &Layout, id: &str) -> AppResult<Installed> {
    download::emit(app, "meta", 0, 1);
    let list = version_list(http).await?;
    let mv = list.iter().find(|v| v.id == id).ok_or_else(|| AppError::Other(format!("unknown version {id}")))?;

    download::run(
        app,
        http,
        "meta",
        vec![Job { url: mv.url.clone(), path: layout.version_json(id), sha1: Some(mv.sha1.clone()), size: None }],
    )
    .await?;
    let raw = std::fs::read_to_string(layout.version_json(id)).map_err(|e| AppError::Storage(e.to_string()))?;
    let v: VersionJson = serde_json::from_str(&raw).map_err(|e| AppError::Other(format!("version json: {e}")))?;

    // Java first: it is the biggest single item and needed to launch.
    let component = v.java_version.as_ref().map(|j| j.component.clone()).unwrap_or_else(|| "jre-legacy".into());
    let java = install_java(app, http, layout, &component).await?;

    // Client jar + libraries (+ log config).
    let libs = resolve_libraries(&v, layout);
    let mut jobs = libs.jobs.clone();
    let c = &v.downloads.client;
    jobs.push(Job { url: c.url.clone(), path: layout.version_jar(id), sha1: Some(c.sha1.clone()), size: Some(c.size) });
    if let Some(lc) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        jobs.push(Job {
            url: lc.file.url.clone(),
            path: layout.assets().join("log_configs").join(&lc.file.id),
            sha1: Some(lc.file.sha1.clone()),
            size: Some(lc.file.size),
        });
    }
    download::run(app, http, "libraries", jobs).await?;

    // Assets.
    let ai = &v.asset_index;
    let index_path = layout.assets().join("indexes").join(format!("{}.json", ai.id));
    download::run(
        app,
        http,
        "assets",
        vec![Job { url: ai.url.clone(), path: index_path.clone(), sha1: Some(ai.sha1.clone()), size: Some(ai.size) }],
    )
    .await?;
    let idx: AssetIndex = serde_json::from_str(
        &std::fs::read_to_string(&index_path).map_err(|e| AppError::Storage(e.to_string()))?,
    )
    .map_err(|e| AppError::Other(format!("asset index: {e}")))?;
    let asset_jobs: Vec<Job> = idx
        .objects
        .values()
        .map(|o| {
            let sub = &o.hash[..2];
            Job {
                url: format!("{ASSET_BASE}/{sub}/{}", o.hash),
                path: layout.assets().join("objects").join(sub).join(&o.hash),
                sha1: Some(o.hash.clone()),
                size: Some(o.size),
            }
        })
        .collect();
    download::run(app, http, "assets", asset_jobs).await?;

    // Legacy natives.
    if !libs.natives.is_empty() {
        extract_natives(&libs.natives, &layout.natives(id))?;
    }

    download::emit(app, "done", 1, 1);
    Ok(Installed { launch_id: v.id.clone(), skip_client_jar: false, version: v, java, libs })
}
