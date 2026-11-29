// Microsoft -> Xbox Live -> XSTS -> Minecraft Services sign-in.
// The user's password is only ever typed into Microsoft's own page in the system browser.

use crate::error::{AppError, AppResult};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::{distr::Alphanumeric, Rng};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Azure app registration "Viento Client" (public client, personal accounts only).
pub const CLIENT_ID: &str = "36bd45a9-abd3-4f02-921d-a28d893a50bb";
const SCOPE: &str = "XboxLive.signin offline_access";
const AUTHORIZE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

pub struct MsTokens {
    pub access_token: String,
    pub refresh_token: String,
}

pub struct McSession {
    pub access_token: String,
    pub expires_in: u64,
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
}

fn progress(app: &AppHandle, step: &str) {
    let _ = app.emit("auth-progress", step);
}

fn random_string(len: usize) -> String {
    rand::rng().sample_iter(&Alphanumeric).take(len).map(char::from).collect()
}

// ---------------------------------------------------------------- Microsoft

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

fn parse_tokens(r: TokenResponse) -> AppResult<MsTokens> {
    match (r.access_token, r.refresh_token) {
        (Some(a), Some(rt)) => Ok(MsTokens { access_token: a, refresh_token: rt }),
        _ => Err(AppError::Microsoft(format!(
            "{}: {}",
            r.error.unwrap_or_default(),
            r.error_description.unwrap_or_default()
        ))),
    }
}

/// Opens the Microsoft sign-in page in the browser and waits for the redirect
/// on a local loopback port (OAuth 2.0 authorization code + PKCE).
pub async fn interactive_login(app: &AppHandle, http: &Client) -> AppResult<MsTokens> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| AppError::Other(format!("cannot open local port: {e}")))?;
    let port = listener.local_addr().map_err(|e| AppError::Other(e.to_string()))?.port();
    let redirect_uri = format!("http://localhost:{port}");

    let verifier = random_string(64);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_string(24);

    let url = url::Url::parse_with_params(
        AUTHORIZE_URL,
        &[
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("redirect_uri", redirect_uri.as_str()),
            ("response_mode", "query"),
            ("scope", SCOPE),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("state", state.as_str()),
            ("prompt", "select_account"),
        ],
    )
    .map_err(|e| AppError::Other(e.to_string()))?;

    progress(app, "browser");
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| AppError::Other(format!("cannot open browser: {e}")))?;

    let code = tokio::time::timeout(LOGIN_TIMEOUT, wait_for_code(listener, &state))
        .await
        .map_err(|_| AppError::Timeout)??;

    progress(app, "microsoft");
    let resp: TokenResponse = http
        .post(TOKEN_URL)
        .form(&[
            ("client_id", CLIENT_ID),
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("code_verifier", verifier.as_str()),
            ("scope", SCOPE),
        ])
        .send()
        .await?
        .json()
        .await?;
    parse_tokens(resp)
}

/// Uses a stored refresh token to get new Microsoft tokens without the browser.
pub async fn refresh(http: &Client, refresh_token: &str) -> AppResult<MsTokens> {
    let resp: TokenResponse = http
        .post(TOKEN_URL)
        .form(&[
            ("client_id", CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("scope", SCOPE),
        ])
        .send()
        .await?
        .json()
        .await?;
    parse_tokens(resp)
}

const DONE_PAGE: &str = "<!doctype html><html><head><meta charset=\"utf-8\"><title>Viento Client</title></head>\
<body style=\"font-family:Segoe UI,sans-serif;background:#0a0e13;color:#e6edf3;display:grid;place-items:center;height:100vh;margin:0\">\
<div style=\"text-align:center\"><h2>Viento Client</h2><p>{MSG}</p></div></body></html>";

async fn wait_for_code(listener: TcpListener, expected_state: &str) -> AppResult<String> {
    loop {
        let (mut sock, _) = listener.accept().await.map_err(|e| AppError::Other(e.to_string()))?;
        let mut buf = vec![0u8; 8192];
        let n = sock.read(&mut buf).await.unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
        let parsed = url::Url::parse(&format!("http://localhost{path}"))
            .map_err(|e| AppError::Other(e.to_string()))?;
        let get = |k: &str| parsed.query_pairs().find(|(key, _)| key == k).map(|(_, v)| v.into_owned());

        let (code, error) = (get("code"), get("error"));
        if code.is_none() && error.is_none() {
            // favicon or other noise: answer and keep waiting
            let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            continue;
        }

        let ok = code.is_some() && get("state").as_deref() == Some(expected_state);
        let msg = if ok {
            "Giri&#351; tamamland&#305;. Bu sekmeyi kapat&#305;p Viento'ya d&#246;nebilirsin. / Sign-in complete, you can close this tab."
        } else {
            "Giri&#351; tamamlanamad&#305;. Viento'ya d&#246;n&#252;p tekrar dene. / Sign-in failed, please try again."
        };
        let body = DONE_PAGE.replace("{MSG}", msg);
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = sock.write_all(resp.as_bytes()).await;
        let _ = sock.shutdown().await;

        if let Some(e) = error {
            let desc = get("error_description").unwrap_or_default();
            return Err(AppError::Cancelled(format!("{e}: {desc}")));
        }
        if !ok {
            return Err(AppError::Other("state mismatch".into()));
        }
        return Ok(code.unwrap());
    }
}

// ---------------------------------------------------------------- Xbox

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxResponse {
    token: String,
    display_claims: DisplayClaims,
}
#[derive(Deserialize)]
struct DisplayClaims {
    xui: Vec<Xui>,
}
#[derive(Deserialize)]
struct Xui {
    uhs: String,
}
#[derive(Deserialize)]
struct XErrBody {
    #[serde(rename = "XErr")]
    xerr: Option<u64>,
}

async fn xbox_user_token(http: &Client, ms_access: &str) -> AppResult<(String, String)> {
    let r = http
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .header("Accept", "application/json")
        .json(&json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_access}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await?;
    if !r.status().is_success() {
        return Err(AppError::Other(format!("Xbox Live user.auth returned {}", r.status())));
    }
    let x: XboxResponse = r.json().await?;
    let uhs = x.display_claims.xui.first().map(|u| u.uhs.clone()).unwrap_or_default();
    Ok((x.token, uhs))
}

async fn xsts_token(http: &Client, xbl_token: &str) -> AppResult<(String, String)> {
    let r = http
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .header("Accept", "application/json")
        .json(&json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await?;
    if r.status() == StatusCode::UNAUTHORIZED {
        let body: XErrBody = r.json().await.unwrap_or(XErrBody { xerr: None });
        return Err(AppError::Xbox(body.xerr.unwrap_or(0)));
    }
    if !r.status().is_success() {
        return Err(AppError::Other(format!("XSTS returned {}", r.status())));
    }
    let x: XboxResponse = r.json().await?;
    let uhs = x.display_claims.xui.first().map(|u| u.uhs.clone()).unwrap_or_default();
    Ok((x.token, uhs))
}

// ---------------------------------------------------------------- Minecraft

#[derive(Deserialize)]
struct McLogin {
    access_token: String,
    expires_in: u64,
}
#[derive(Deserialize)]
struct Entitlements {
    #[serde(default)]
    items: Vec<EntItem>,
}
#[derive(Deserialize)]
struct EntItem {
    name: String,
}
#[derive(Deserialize)]
struct McProfile {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<McSkin>,
}
#[derive(Deserialize)]
struct McSkin {
    state: String,
    url: String,
}

/// Turns a Microsoft access token into a Minecraft session and verifies game ownership.
pub async fn minecraft_login(app: &AppHandle, http: &Client, ms_access: &str) -> AppResult<McSession> {
    progress(app, "xbox");
    let (xbl, _) = xbox_user_token(http, ms_access).await?;

    progress(app, "xsts");
    let (xsts, uhs) = xsts_token(http, &xbl).await?;

    progress(app, "minecraft");
    let r = http
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts}") }))
        .send()
        .await?;
    if r.status() == StatusCode::FORBIDDEN {
        // New Azure app IDs get 403 until Mojang approves them (aka.ms/mce-reviewappid).
        return Err(AppError::AppNotApproved);
    }
    if !r.status().is_success() {
        return Err(AppError::Other(format!("login_with_xbox returned {}", r.status())));
    }
    let login: McLogin = r.json().await?;
    let bearer = format!("Bearer {}", login.access_token);

    progress(app, "ownership");
    let ent: Entitlements = http
        .get("https://api.minecraftservices.com/entitlements/mcstore")
        .header("Authorization", &bearer)
        .send()
        .await?
        .json()
        .await?;
    let owns = ent
        .items
        .iter()
        .any(|i| i.name == "game_minecraft" || i.name == "product_minecraft");
    if !owns {
        return Err(AppError::NoGame);
    }

    progress(app, "profile");
    let r = http
        .get("https://api.minecraftservices.com/minecraft/profile")
        .header("Authorization", &bearer)
        .send()
        .await?;
    if r.status() == StatusCode::NOT_FOUND {
        return Err(AppError::NoProfile);
    }
    if !r.status().is_success() {
        return Err(AppError::Other(format!("profile returned {}", r.status())));
    }
    let p: McProfile = r.json().await?;
    let skin_url = p
        .skins
        .iter()
        .find(|s| s.state == "ACTIVE")
        .or_else(|| p.skins.first())
        .map(|s| s.url.replace("http://", "https://"));

    Ok(McSession {
        access_token: login.access_token,
        expires_in: login.expires_in,
        uuid: p.id,
        name: p.name,
        skin_url,
    })
}
