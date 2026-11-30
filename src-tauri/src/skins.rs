// Official skin/cape management through Minecraft Services (signed-in, game-owning accounts only).

use crate::error::{AppError, AppResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::Path;

const API: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Serialize, Deserialize, Clone)]
pub struct Skin {
    pub id: String,
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub variant: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Cape {
    pub id: String,
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub alias: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<Skin>,
    #[serde(default)]
    pub capes: Vec<Cape>,
}

async fn parse(r: reqwest::Response) -> AppResult<Profile> {
    let status = r.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(AppError::AppNotApproved);
    }
    if !status.is_success() {
        let body = r.text().await.unwrap_or_default();
        return Err(AppError::Other(format!("skin request failed ({status}): {}", body.chars().take(200).collect::<String>())));
    }
    Ok(r.json().await?)
}

pub async fn profile(http: &Client, token: &str) -> AppResult<Profile> {
    parse(http.get(API).bearer_auth(token).send().await?).await
}

/// Uploads a 64x64 (or legacy 64x32) PNG. variant: "classic" | "slim".
pub async fn upload(http: &Client, token: &str, png: &Path, variant: &str) -> AppResult<Profile> {
    let bytes = std::fs::read(png).map_err(|e| AppError::Storage(e.to_string()))?;
    if bytes.len() > 512 * 1024 || !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err(AppError::Other("choose a PNG skin file (64x64)".into()));
    }
    let part = reqwest::multipart::Part::bytes(bytes).file_name("skin.png").mime_str("image/png").map_err(|e| AppError::Other(e.to_string()))?;
    let form = reqwest::multipart::Form::new().text("variant", variant.to_string()).part("file", part);
    parse(http.post(format!("{API}/skins")).bearer_auth(token).multipart(form).send().await?).await
}

pub async fn reset(http: &Client, token: &str) -> AppResult<Profile> {
    parse(http.delete(format!("{API}/skins/active")).bearer_auth(token).send().await?).await
}

pub async fn set_cape(http: &Client, token: &str, cape_id: Option<&str>) -> AppResult<Profile> {
    let r = match cape_id {
        Some(id) => http.put(format!("{API}/capes/active")).bearer_auth(token).json(&serde_json::json!({ "capeId": id })).send().await?,
        None => http.delete(format!("{API}/capes/active")).bearer_auth(token).send().await?,
    };
    parse(r).await
}
