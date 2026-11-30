// Share codes: a whole profile (game version, loader, exact Modrinth versions of its mods,
// resource packs and shaders) packed into one copy-pasteable text, e.g. "VNT1-eJy...".
// No server needed: the code itself carries the list. Files that are not on Modrinth
// cannot be shared this way and are reported back.

use crate::download::{self, Job};
use crate::error::{AppError, AppResult};
use crate::modrinth;
use crate::profiles::{ProfileInput, ProfileStore};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;
use tauri::AppHandle;

const PREFIX: &str = "VNT1-";

#[derive(Serialize, Deserialize)]
struct Pack {
    /// profile name
    n: String,
    /// game version
    mc: String,
    /// loader + version
    l: String,
    lv: Option<String>,
    /// Modrinth version ids: mods, resource packs, shaders
    #[serde(default)]
    m: Vec<String>,
    #[serde(default)]
    r: Vec<String>,
    #[serde(default)]
    s: Vec<String>,
}

#[derive(Serialize)]
pub struct ShareResult {
    pub code: String,
    pub count: usize,
    /// Files that are not on Modrinth (not included).
    pub skipped: Vec<String>,
}

fn encode(p: &Pack) -> AppResult<String> {
    let json = serde_json::to_vec(p).map_err(|e| AppError::Other(e.to_string()))?;
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&json).map_err(|e| AppError::Other(e.to_string()))?;
    let bytes = enc.finish().map_err(|e| AppError::Other(e.to_string()))?;
    Ok(format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes)))
}

fn decode(code: &str) -> AppResult<Pack> {
    let body = code.trim().strip_prefix(PREFIX).ok_or_else(|| AppError::Other("not a Viento share code".into()))?;
    let bytes = URL_SAFE_NO_PAD.decode(body.trim()).map_err(|_| AppError::Other("share code is damaged".into()))?;
    let mut json = Vec::new();
    // Hard cap so a crafted code cannot blow up memory.
    DeflateDecoder::new(&bytes[..]).take(1_000_000).read_to_end(&mut json).map_err(|_| AppError::Other("share code is damaged".into()))?;
    let p: Pack = serde_json::from_slice(&json).map_err(|_| AppError::Other("share code is damaged".into()))?;
    if p.m.len() + p.r.len() + p.s.len() > 1000 {
        return Err(AppError::Other("share code lists too many files".into()));
    }
    let id_ok = |s: &String| s.len() <= 16 && s.chars().all(|c| c.is_ascii_alphanumeric());
    if !p.m.iter().chain(&p.r).chain(&p.s).all(id_ok) {
        return Err(AppError::Other("share code contains invalid ids".into()));
    }
    Ok(p)
}

/// Builds a share code from a profile's enabled content.
pub async fn create(http: &Client, profile_dir: &Path, name: &str, mc: &str, loader: &str, lv: Option<&str>) -> AppResult<ShareResult> {
    let files = modrinth::list_installed(http, profile_dir, mc, loader, false).await?;
    let mut p = Pack { n: name.into(), mc: mc.into(), l: loader.into(), lv: lv.map(String::from), m: vec![], r: vec![], s: vec![] };
    let mut skipped = vec![];
    for f in files.into_iter().filter(|f| f.enabled && f.kind != "datapack") {
        match f.version_id {
            Some(v) => match f.kind.as_str() {
                "resourcepack" => p.r.push(v),
                "shader" => p.s.push(v),
                _ => p.m.push(v),
            },
            // viento-hud.jar is added by the launcher itself, no need to report it
            None if f.file_name == "viento-hud.jar" => {}
            None => skipped.push(f.file_name),
        }
    }
    let count = p.m.len() + p.r.len() + p.s.len();
    Ok(ShareResult { code: encode(&p)?, count, skipped })
}

/// Creates a new profile from a share code and downloads everything in it.
pub async fn import(app: &AppHandle, http: &Client, data_dir: &Path, code: &str) -> AppResult<String> {
    let p = decode(code)?;
    let mut store = ProfileStore::open(data_dir);
    let profile = store.create(ProfileInput {
        name: p.n.chars().take(64).collect(),
        mc_version: p.mc.clone(),
        loader: p.l.clone(),
        loader_version: p.lv.clone(),
        ram_mb: None,
        color: "#3ec5e8".into(),
    })?;
    let dir = store.dir(&profile.id);

    let r: AppResult<()> = async {
        let mut jobs = vec![];
        for (ids, folder) in [(&p.m, "mods"), (&p.r, "resourcepacks"), (&p.s, "shaderpacks")] {
            for chunk in ids.chunks(100) {
                if chunk.is_empty() {
                    continue;
                }
                let versions: Vec<modrinth::Version> = http
                    .get("https://api.modrinth.com/v2/versions")
                    .query(&[("ids", serde_json::to_string(chunk).unwrap())])
                    .send()
                    .await?
                    .error_for_status()?
                    .json()
                    .await?;
                for v in versions {
                    if let Some(f) = v.files.iter().find(|f| f.primary).or_else(|| v.files.first()) {
                        jobs.push(Job {
                            url: f.url.clone(),
                            path: dir.join(folder).join(&f.filename),
                            sha1: f.hashes.get("sha1").cloned(),
                            size: Some(f.size),
                        });
                    }
                }
            }
        }
        download::run(app, http, "mods", jobs).await?;
        Ok(())
    }
    .await;
    if let Err(e) = r {
        let _ = store.delete(&profile.id, true);
        return Err(e);
    }
    download::emit(app, "done", 1, 1);
    Ok(profile.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_rejects() {
        let p = Pack {
            n: "SMP".into(),
            mc: "1.21.4".into(),
            l: "fabric".into(),
            lv: Some("0.16.14".into()),
            m: (0..60).map(|i| format!("AbCd{i:04}")).collect(),
            r: vec!["Zz12Yy34".into()],
            s: vec![],
        };
        let code = encode(&p).unwrap();
        assert!(code.starts_with("VNT1-"));
        assert!(code.len() < 1000, "60 mods fit in a chat message ({} chars)", code.len());
        let back = decode(&code).unwrap();
        assert_eq!(back.m.len(), 60);
        assert_eq!(back.lv.as_deref(), Some("0.16.14"));
        assert!(decode("hello").is_err());
        assert!(decode("VNT1-!!!").is_err());
    }
}
