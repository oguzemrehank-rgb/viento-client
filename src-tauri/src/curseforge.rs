// CurseForge Core API (https://api.curseforge.com). Needs an API key, which is
// injected at build time (CURSEFORGE_API_KEY) and never stored in the repository.
// Downloads go through the official CDN with the key, so authors keep their stats.
// Files whose authors disabled third-party distribution are never downloaded here:
// the user is sent to the CurseForge page instead.

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use tauri::AppHandle;

const API: &str = "https://api.curseforge.com/v1";
const MINECRAFT: u32 = 432;

/// Build-time key (release builds) or, in dev builds, the CURSEFORGE_API_KEY env var.
pub fn api_key() -> Option<String> {
    if let Some(k) = option_env!("CURSEFORGE_API_KEY") {
        if !k.trim().is_empty() {
            return Some(k.trim().to_string());
        }
    }
    if cfg!(debug_assertions) {
        return std::env::var("CURSEFORGE_API_KEY").ok().filter(|k| !k.trim().is_empty());
    }
    None
}

/// HTTP client that sends the key on every request (API and CDN).
pub fn client(user_agent: &str) -> Option<Client> {
    let key = api_key()?;
    let mut h = HeaderMap::new();
    h.insert("x-api-key", HeaderValue::from_str(&key).ok()?);
    h.insert("Accept", HeaderValue::from_static("application/json"));
    Client::builder().user_agent(user_agent).default_headers(h).build().ok()
}

pub fn class_id(kind: &str) -> u32 {
    match kind {
        "resourcepack" => 12,
        "shader" => 6552,
        "modpack" => 4471,
        _ => 6,
    }
}

fn loader_type(loader: &str) -> Option<u32> {
    match loader {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

/// ModsSearchSortField: 1 Featured, 2 Popularity, 3 LastUpdated, 4 Name, 6 TotalDownloads, 11 ReleasedDate.
fn sort_field(index: &str) -> u32 {
    match index {
        "downloads" => 6,
        "updated" => 3,
        "newest" => 11,
        "follows" => 2,
        _ => 2,
    }
}

// ------------------------------------------------------------ types

#[derive(Deserialize)]
struct Page<T> {
    data: T,
    pagination: Option<Pagination>,
}
#[derive(Deserialize)]
struct Pagination {
    #[serde(rename = "totalCount")]
    total_count: u64,
}
#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
struct CfMod {
    id: u64,
    name: String,
    slug: String,
    summary: String,
    #[serde(rename = "downloadCount")]
    download_count: f64,
    logo: Option<CfLogo>,
    #[serde(default)]
    authors: Vec<CfAuthor>,
    links: Option<CfLinks>,
    #[serde(rename = "allowModDistribution")]
    allow_mod_distribution: Option<bool>,
}
#[derive(Deserialize)]
struct CfLogo {
    #[serde(rename = "thumbnailUrl")]
    thumbnail_url: Option<String>,
}
#[derive(Deserialize)]
struct CfAuthor {
    name: String,
}
#[derive(Deserialize)]
struct CfLinks {
    #[serde(rename = "websiteUrl")]
    website_url: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct CfFile {
    pub id: u64,
    #[serde(rename = "fileName")]
    pub file_name: String,
    #[serde(rename = "downloadUrl")]
    pub download_url: Option<String>,
    #[serde(default)]
    pub hashes: Vec<CfHash>,
    #[serde(rename = "fileLength")]
    pub file_length: u64,
    #[serde(default)]
    pub dependencies: Vec<CfDep>,
    #[serde(rename = "releaseType")]
    pub release_type: u32,
}
#[derive(Deserialize, Clone)]
pub struct CfHash {
    pub value: String,
    pub algo: u32,
}
#[derive(Deserialize, Clone)]
pub struct CfDep {
    #[serde(rename = "modId")]
    pub mod_id: u64,
    #[serde(rename = "relationType")]
    pub relation_type: u32,
}

/// Same shape the UI uses for Modrinth results.
#[derive(Serialize)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub display_categories: Vec<String>,
    pub website_url: Option<String>,
}

#[derive(Serialize)]
pub struct SearchResult {
    pub hits: Vec<Hit>,
    pub total_hits: u64,
}

/// Result of an install: downloaded files, plus projects the user must download by hand.
#[derive(Serialize, Default)]
pub struct InstallResult {
    pub installed: Vec<String>,
    pub manual: Vec<ManualDownload>,
}
#[derive(Serialize)]
pub struct ManualDownload {
    pub name: String,
    pub url: String,
    pub file_name: String,
}

fn check(r: reqwest::Response) -> AppResult<reqwest::Response> {
    match r.status().as_u16() {
        401 | 403 => Err(AppError::Other("CurseForge rejected the API key".into())),
        429 => Err(AppError::Network("CurseForge rate limit reached, try again later".into())),
        _ => Ok(r.error_for_status()?),
    }
}

fn website(m: &CfMod) -> String {
    m.links
        .as_ref()
        .and_then(|l| l.website_url.clone())
        .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{}", m.slug))
}

// ------------------------------------------------------------ API

pub async fn search(http: &Client, query: &str, kind: &str, mc: &str, loader: &str, index: &str, offset: u32) -> AppResult<SearchResult> {
    let mut q: Vec<(&str, String)> = vec![
        ("gameId", MINECRAFT.to_string()),
        ("classId", class_id(kind).to_string()),
        ("searchFilter", query.to_string()),
        ("gameVersion", mc.to_string()),
        ("sortField", sort_field(index).to_string()),
        ("sortOrder", "desc".into()),
        ("index", offset.to_string()),
        ("pageSize", "20".into()),
    ];
    if kind == "mod" {
        if let Some(lt) = loader_type(loader) {
            q.push(("modLoaderType", lt.to_string()));
        }
    }
    let r = http.get(format!("{API}/mods/search")).query(&q).send().await?;
    let page: Page<Vec<CfMod>> = check(r)?.json().await?;
    let total = page.pagination.map(|p| p.total_count).unwrap_or(0).min(10_000);
    Ok(SearchResult {
        total_hits: total,
        hits: page
            .data
            .into_iter()
            .map(|m| Hit {
                website_url: Some(website(&m)),
                project_id: format!("cf:{}", m.id),
                slug: m.slug,
                title: m.name,
                description: m.summary,
                author: m.authors.first().map(|a| a.name.clone()).unwrap_or_default(),
                downloads: m.download_count as u64,
                icon_url: m.logo.and_then(|l| l.thumbnail_url),
                display_categories: vec![],
            })
            .collect(),
    })
}

async fn get_mod(http: &Client, id: u64) -> AppResult<CfMod> {
    let r = http.get(format!("{API}/mods/{id}")).send().await?;
    Ok(check(r)?.json::<Data<CfMod>>().await?.data)
}

/// Newest compatible file first (releases before betas/alphas of the same date order).
pub async fn compatible_files(http: &Client, id: u64, kind: &str, mc: &str, loader: &str) -> AppResult<Vec<CfFile>> {
    let mut q: Vec<(&str, String)> = vec![("gameVersion", mc.to_string()), ("pageSize", "50".into())];
    if kind == "mod" {
        if let Some(lt) = loader_type(loader) {
            q.push(("modLoaderType", lt.to_string()));
        }
    }
    let r = http.get(format!("{API}/mods/{id}/files")).query(&q).send().await?;
    let mut files = check(r)?.json::<Data<Vec<CfFile>>>().await?.data;
    // Prefer stable releases; the API already returns newest first.
    files.sort_by_key(|f| f.release_type);
    Ok(files)
}

fn folder_for(kind: &str) -> &'static str {
    match kind {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        _ => "mods",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_and_files_shapes() {
        let search = r#"{"data":[{"id":238222,"gameId":432,"name":"Just Enough Items (JEI)","slug":"jei",
            "links":{"websiteUrl":"https://www.curseforge.com/minecraft/mc-mods/jei","wikiUrl":null},
            "summary":"View Items and Recipes","status":4,"downloadCount":350000000.0,"classId":6,
            "authors":[{"id":1,"name":"mezz","url":"x"}],"logo":{"id":1,"modId":238222,"thumbnailUrl":"https://media.forgecdn.net/t.png","url":"u"},
            "allowModDistribution":true}],
            "pagination":{"index":0,"pageSize":20,"resultCount":1,"totalCount":42}}"#;
        let p: Page<Vec<CfMod>> = serde_json::from_str(search).unwrap();
        assert_eq!(p.data[0].slug, "jei");
        assert_eq!(p.pagination.unwrap().total_count, 42);
        assert_eq!(website(&p.data[0]), "https://www.curseforge.com/minecraft/mc-mods/jei");

        let files = r#"{"data":[{"id":5101366,"gameId":432,"modId":238222,"isAvailable":true,"displayName":"jei 19",
            "fileName":"jei-1.21.1-neoforge-19.jar","releaseType":1,"fileStatus":4,
            "hashes":[{"value":"ABCDEF0123","algo":1},{"value":"00","algo":2}],"fileLength":1234,
            "downloadUrl":null,"gameVersions":["1.21.1","NeoForge"],
            "dependencies":[{"modId":1,"relationType":3},{"modId":2,"relationType":2}]}]}"#;
        let f: Data<Vec<CfFile>> = serde_json::from_str(files).unwrap();
        assert!(f.data[0].download_url.is_none(), "restricted files have no URL");
        assert_eq!(f.data[0].dependencies.iter().filter(|d| d.relation_type == 3).count(), 1);
        assert_eq!(f.data[0].hashes.iter().find(|h| h.algo == 1).unwrap().value.to_lowercase(), "abcdef0123");
    }
}

/// Installs a mod and its required dependencies (relationType 3).
pub async fn install(
    app: &AppHandle,
    http: &Client,
    profile_dir: &Path,
    kind: &str,
    mc: &str,
    loader: &str,
    mod_id: u64,
) -> AppResult<InstallResult> {
    let dir = profile_dir.join(folder_for(kind));
    let mut queue = vec![mod_id];
    let mut seen = HashSet::new();
    let mut jobs = vec![];
    let mut result = InstallResult::default();

    while let Some(id) = queue.pop() {
        if !seen.insert(id) {
            continue;
        }
        let m = get_mod(http, id).await?;
        let file = compatible_files(http, id, kind, mc, loader)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| AppError::Other(format!("{} has no file for {mc} / {loader}", m.name)))?;
        if dir.join(&file.file_name).exists() {
            continue;
        }
        let allowed = m.allow_mod_distribution != Some(false);
        match (&file.download_url, allowed) {
            (Some(url), true) => {
                jobs.push(Job {
                    url: url.clone(),
                    path: dir.join(&file.file_name),
                    sha1: file.hashes.iter().find(|h| h.algo == 1).map(|h| h.value.to_lowercase()),
                    size: Some(file.file_length),
                });
                result.installed.push(file.file_name.clone());
            }
            _ => result.manual.push(ManualDownload {
                name: m.name.clone(),
                url: format!("{}/files/{}", website(&m).trim_end_matches('/'), file.id),
                file_name: file.file_name.clone(),
            }),
        }
        if kind == "mod" {
            queue.extend(file.dependencies.iter().filter(|d| d.relation_type == 3).map(|d| d.mod_id));
        }
    }
    download::run(app, http, "mods", jobs).await?;
    download::emit(app, "done", 1, 1);
    Ok(result)
}
