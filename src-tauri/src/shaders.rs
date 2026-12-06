// "Viento Shader": the launcher's default shader pack (Iris on Fabric/Quilt/NeoForge, Oculus on Forge).
// It is Photon Shaders by SixthSurge (Benjamin Stott), one of the most downloaded packs on Modrinth.
// The Photon license allows redistributing modified copies (not on Modrinth/CurseForge, not for money)
// as long as its LICENSE file is included. We do not host the pack: the launcher downloads the official
// file from Modrinth on the player's PC (hash checked), renames it and adds a credits file.
// Changes: file name and the "INFO" title in the lang files; LICENSE kept; VIENTO_CREDITS.txt added.

use crate::error::{AppError, AppResult};
use reqwest::Client;
use serde::Serialize;
use sha2::{Digest, Sha512};
use std::io::{Read, Write};
use std::path::Path;

pub const FILE_NAME: &str = "Viento Shader.zip";
const PROJECT: &str = "photon-shader";

const CREDITS: &str = "Viento Shader\r\n\
=============\r\n\
Viento Shader is Photon Shaders by SixthSurge (Benjamin Stott), renamed for Viento Client.\r\n\
All shader code and the look are their work. Original: https://github.com/sixthsurge/photon\r\n\
License: see LICENSE in this file (Photon Shaders License Agreement). Not sold, free for everyone.\r\n";

#[derive(Serialize)]
pub struct Status {
    pub installed: bool,
    /// Photon version the installed copy was made from ("" if unknown).
    pub version: String,
    pub active: bool,
}

fn marker(profile_dir: &Path) -> std::path::PathBuf {
    profile_dir.join(".viento").join("viento-shader.txt")
}

pub fn status(profile_dir: &Path) -> Status {
    let installed = profile_dir.join("shaderpacks").join(FILE_NAME).is_file();
    let version = std::fs::read_to_string(marker(profile_dir)).unwrap_or_default().trim().to_string();
    let active = CONFIGS.iter().any(|c| {
        std::fs::read_to_string(profile_dir.join("config").join(c))
            .map(|s| s.lines().any(|l| l.trim() == format!("shaderPack={FILE_NAME}")))
            .unwrap_or(false)
    });
    Status { installed, version: if installed { version } else { String::new() }, active }
}

/// Newest Photon release on Modrinth that lists this game version (any version if none does).
async fn pick(http: &Client, mc: &str) -> AppResult<(String, String, String, String)> {
    let url = format!("https://api.modrinth.com/v2/project/{PROJECT}/version");
    let list: Vec<serde_json::Value> = http.get(&url).send().await?.error_for_status()?.json().await?;
    let fits = |v: &&serde_json::Value| v["game_versions"].as_array().map_or(false, |a| a.iter().any(|g| g == mc));
    let v = list.iter().find(fits).or_else(|| list.first()).ok_or_else(|| AppError::Other("no Photon version found".into()))?;
    let f = v["files"]
        .as_array()
        .and_then(|a| a.iter().find(|f| f["primary"].as_bool().unwrap_or(false)).or_else(|| a.first()))
        .ok_or_else(|| AppError::Other("no file".into()))?;
    let get = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
    Ok((get(&v["version_number"]), get(&f["url"]), get(&f["hashes"]["sha512"]), get(&f["filename"])))
}

/// Rewrites the pack: same files, renamed title, credits added.
fn repack(src: &[u8], out: &Path) -> AppResult<()> {
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(src)).map_err(|e| AppError::Other(format!("bad zip: {e}")))?;
    if zin.by_name("LICENSE").is_err() {
        return Err(AppError::Other("pack has no LICENSE file".into()));
    }
    let tmp = out.with_extension("zip.part");
    {
        let f = std::fs::File::create(&tmp).map_err(|e| AppError::Storage(e.to_string()))?;
        let mut zout = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for i in 0..zin.len() {
            let mut e = zin.by_index(i).map_err(|e| AppError::Other(e.to_string()))?;
            let name = e.name().to_string();
            if e.is_dir() {
                zout.add_directory(name, opts).map_err(|e| AppError::Other(e.to_string()))?;
                continue;
            }
            let mut buf = vec![];
            e.read_to_end(&mut buf).map_err(|e| AppError::Other(e.to_string()))?;
            if name.starts_with("shaders/lang/") && name.ends_with(".lang") {
                let text = String::from_utf8_lossy(&buf);
                let fixed: Vec<String> = text
                    .lines()
                    .map(|l| {
                        let t = l.trim_start();
                        if t.starts_with("option.INFO ") || t.starts_with("option.INFO=") {
                            "option.INFO = Viento Shader (Photon by SixthSurge)".to_string()
                        } else {
                            l.to_string()
                        }
                    })
                    .collect();
                buf = (fixed.join("\n") + "\n").into_bytes();
            }
            zout.start_file(name, opts).map_err(|e| AppError::Other(e.to_string()))?;
            zout.write_all(&buf).map_err(|e| AppError::Storage(e.to_string()))?;
        }
        zout.start_file("VIENTO_CREDITS.txt", opts).map_err(|e| AppError::Other(e.to_string()))?;
        zout.write_all(CREDITS.as_bytes()).map_err(|e| AppError::Storage(e.to_string()))?;
        zout.finish().map_err(|e| AppError::Other(e.to_string()))?;
    }
    std::fs::rename(&tmp, out).map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(())
}

/// Iris and Oculus (Iris port for Forge) config files.
const CONFIGS: [&str; 2] = ["iris.properties", "oculus.properties"];

/// Turns the pack on in Iris / Oculus (shaderPack + enableShaders). Oculus file only when Oculus is there.
pub fn activate(profile_dir: &Path) -> AppResult<()> {
    let oculus = std::fs::read_dir(profile_dir.join("mods"))
        .map(|rd| rd.filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with("oculus")))
        .unwrap_or(false);
    write_config(profile_dir, CONFIGS[0])?;
    if oculus || profile_dir.join("config").join(CONFIGS[1]).exists() {
        write_config(profile_dir, CONFIGS[1])?;
    }
    Ok(())
}

fn write_config(profile_dir: &Path, name: &str) -> AppResult<()> {
    let p = profile_dir.join("config").join(name);
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    let mut lines: Vec<String> = old
        .lines()
        .filter(|l| !l.starts_with("shaderPack=") && !l.starts_with("enableShaders="))
        .map(String::from)
        .collect();
    lines.push(format!("shaderPack={FILE_NAME}"));
    lines.push("enableShaders=true".into());
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::write(&p, lines.join("\n") + "\n").map_err(|e| AppError::Storage(e.to_string()))?;
    Ok(())
}

/// Downloads Photon from Modrinth, checks the hash and writes shaderpacks/Viento Shader.zip.
pub async fn install(http: &Client, profile_dir: &Path, mc: &str, activate_it: bool) -> AppResult<String> {
    let (version, url, sha512, _file) = pick(http, mc).await?;
    if !url.starts_with("https://cdn.modrinth.com/") {
        return Err(AppError::Other("unexpected download host".into()));
    }
    let bytes = http.get(&url).send().await?.error_for_status()?.bytes().await?;
    let got = hex(&Sha512::digest(&bytes));
    if sha512.is_empty() || !got.eq_ignore_ascii_case(&sha512) {
        return Err(AppError::Other("shader download hash mismatch".into()));
    }
    let dir = profile_dir.join("shaderpacks");
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Storage(e.to_string()))?;
    let out = dir.join(FILE_NAME);
    let data = bytes.to_vec();
    let o = out.clone();
    tokio::task::spawn_blocking(move || repack(&data, &o)).await.map_err(|e| AppError::Other(e.to_string()))??;
    let m = marker(profile_dir);
    let _ = std::fs::create_dir_all(m.parent().unwrap());
    let _ = std::fs::write(&m, &version);
    if activate_it {
        activate(profile_dir)?;
    }
    Ok(version)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repack_renames_title_and_keeps_license() {
        let mut src = std::io::Cursor::new(vec![]);
        {
            let mut z = zip::ZipWriter::new(&mut src);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("LICENSE", o).unwrap();
            z.write_all(b"Photon license").unwrap();
            z.start_file("shaders/lang/en_US.lang", o).unwrap();
            z.write_all(b"option.INFO                            = Photon Shaders\nscreen.x = X\n").unwrap();
            z.finish().unwrap();
        }
        let dir = std::env::temp_dir().join(format!("viento-shader-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join(FILE_NAME);
        repack(src.get_ref(), &out).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
        let mut s = String::new();
        z.by_name("shaders/lang/en_US.lang").unwrap().read_to_string(&mut s).unwrap();
        assert!(s.contains("Viento Shader (Photon by SixthSurge)"));
        assert!(s.contains("screen.x = X"));
        assert!(z.by_name("LICENSE").is_ok());
        assert!(z.by_name("VIENTO_CREDITS.txt").is_ok());
        activate(&dir).unwrap();
        assert!(status(&dir).active);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
