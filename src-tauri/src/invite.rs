// Invite codes: Viento only runs after a valid invite code is entered.
// A code is signed offline by the owner (tools/invite.mjs, private key in .secrets/, never committed);
// the launcher only has the public key, so nobody can make codes from the exe.
// Code = "VNT-" + base64url( [1 ver][1 role][6 id][4 issued unix secs BE] + [64 Ed25519 signature] ).
// Roles: developer, tester, normal. A higher role is given with a new code (Settings).
// Single use: the first activation binds the code to this PC (hash of the Windows MachineGuid) and,
// with the build-time token VIENTO_COMMUNITY_TOKEN, claims the code id in the community GitHub repo,
// so another PC cannot use it. The same PC may re-enter it (reinstall).
// Microsoft sign-in is NOT part of this: it stays required for playing (owned game), as before.

use crate::error::{AppError, AppResult};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Public half of the invite key (.secrets/invite-private.pem).
const PUBLIC_KEY: [u8; 32] = include!("invite_pubkey.in");

const REPO: &str = match option_env!("VIENTO_COMMUNITY_REPO") {
    Some(r) => r,
    None => "oguzemrehank-rgb/viento-community",
};
const REVOKED_URL: &str = match option_env!("VIENTO_REVOKED_URL") {
    Some(u) => u,
    None => "https://raw.githubusercontent.com/oguzemrehank-rgb/viento-community/main/revoked.json",
};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Normal,
    Tester,
    Developer,
}

#[derive(Debug, Clone)]
pub struct Code {
    pub role: Role,
    /// 12 hex chars
    pub id: String,
    #[allow(dead_code)]
    pub issued: u64,
}

/// Saved in <app data>/invite.json.
#[derive(Serialize, Deserialize, Clone)]
pub struct Activation {
    pub code: String,
    pub role: Role,
    pub id: String,
    /// Hash of the PC the code belongs to.
    pub device: String,
    pub activated: u64,
}

#[derive(Serialize)]
pub struct Status {
    pub active: bool,
    pub role: Option<Role>,
    /// Why the stored activation is not valid ("other_pc", "revoked"...).
    pub reason: Option<String>,
    /// Single-use claim check is built in.
    pub registry: bool,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hash(s: &str) -> String {
    let h = Sha256::digest(format!("viento-invite:{}", s.trim().to_lowercase()).as_bytes());
    h.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Windows MachineGuid (survives reinstalling Viento); fallback: a random id kept in app data.
fn machine_id(app_data: &Path) -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(out) = std::process::Command::new("reg")
            .args(["query", r"HKLM\SOFTWARE\Microsoft\Cryptography", "/v", "MachineGuid"])
            .creation_flags(0x0800_0000)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(id) = text.lines().find(|l| l.contains("MachineGuid")).and_then(|l| l.split_whitespace().last()) {
                if id.len() >= 32 {
                    return id.to_string();
                }
            }
        }
    }
    let p = app_data.join("device-id");
    if let Ok(id) = std::fs::read_to_string(&p) {
        if !id.trim().is_empty() {
            return id.trim().to_string();
        }
    }
    let id: String = (0..16).map(|_| format!("{:02x}", rand::random::<u8>())).collect();
    let _ = std::fs::create_dir_all(app_data);
    let _ = std::fs::write(&p, &id);
    id
}

pub fn device_hash(app_data: &Path) -> String {
    hash(&machine_id(app_data))
}

pub fn parse(code: &str) -> AppResult<Code> {
    parse_with(code, &PUBLIC_KEY)
}

fn parse_with(code: &str, key: &[u8; 32]) -> AppResult<Code> {
    let bad = || AppError::Other("invalid_code".into());
    let body: String = code.trim().chars().filter(|c| !c.is_whitespace()).collect();
    let body = body.strip_prefix("VNT-").ok_or_else(bad)?;
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body).map_err(|_| bad())?;
    if raw.len() != 12 + 64 || raw[0] != 1 {
        return Err(bad());
    }
    let (msg, sig) = raw.split_at(12);
    let vk = VerifyingKey::from_bytes(key).map_err(|_| bad())?;
    let sig = Signature::from_slice(sig).map_err(|_| bad())?;
    vk.verify(msg, &sig).map_err(|_| bad())?;
    let role = match msg[1] {
        0 => Role::Normal,
        1 => Role::Tester,
        2 => Role::Developer,
        _ => return Err(bad()),
    };
    let id: String = msg[2..8].iter().map(|b| format!("{b:02x}")).collect();
    let issued = u32::from_be_bytes([msg[8], msg[9], msg[10], msg[11]]) as u64;
    Ok(Code { role, id, issued })
}

fn file(app_data: &Path) -> std::path::PathBuf {
    app_data.join("invite.json")
}

pub fn load(app_data: &Path) -> Option<Activation> {
    std::fs::read_to_string(file(app_data)).ok().and_then(|s| serde_json::from_str(&s).ok())
}

fn save(app_data: &Path, a: &Activation) -> AppResult<()> {
    let s = serde_json::to_string_pretty(a).map_err(|e| AppError::Other(e.to_string()))?;
    std::fs::create_dir_all(app_data).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::write(file(app_data), s).map_err(|e| AppError::Storage(e.to_string()))
}

fn token() -> Option<&'static str> {
    option_env!("VIENTO_COMMUNITY_TOKEN").filter(|t| !t.trim().is_empty())
}

/// Local check: signature still valid, code made for this PC, not revoked.
pub fn status(app_data: &Path, device: &str, revoked: &[String]) -> Status {
    let registry = token().is_some();
    let Some(a) = load(app_data) else {
        return Status { active: false, role: None, reason: None, registry };
    };
    let reason = if parse(&a.code).map(|c| c.id != a.id).unwrap_or(true) {
        Some("invalid_code")
    } else if revoked.iter().any(|r| r == &a.id) {
        Some("revoked")
    } else if a.device != device {
        Some("other_pc")
    } else {
        None
    };
    Status {
        active: reason.is_none(),
        role: Some(a.role),
        reason: reason.map(String::from),
        registry,
    }
}

/// Revoked code ids (public list in the community repo). Network errors = empty list.
pub async fn revoked(http: &Client) -> Vec<String> {
    let r = async {
        let v: serde_json::Value = http.get(REVOKED_URL).send().await?.error_for_status()?.json().await?;
        Ok::<_, reqwest::Error>(v)
    }
    .await;
    match r {
        Ok(v) => v["revoked"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        Err(_) => vec![],
    }
}

/// Who already claimed this code id: Some(device hash) or None.
async fn claimed_by(http: &Client, tok: &str, id: &str) -> AppResult<Option<String>> {
    let url = format!("https://api.github.com/search/issues?q=repo:{REPO}+in:title+%22claim+{id}%22");
    let v: serde_json::Value = http
        .get(&url)
        .header("Authorization", format!("Bearer {tok}"))
        .header("User-Agent", "viento-client")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let items = v["items"].as_array().cloned().unwrap_or_default();
    // oldest claim wins
    let mut claims: Vec<(String, String)> = items
        .iter()
        .filter(|i| i["title"].as_str() == Some(&format!("claim {id}")))
        .filter_map(|i| {
            let body = i["body"].as_str()?;
            let acc = body.lines().find_map(|l| l.strip_prefix("device: "))?.trim().to_string();
            Some((i["created_at"].as_str().unwrap_or("").to_string(), acc))
        })
        .collect();
    claims.sort();
    Ok(claims.into_iter().next().map(|(_, a)| a))
}

async fn claim(http: &Client, tok: &str, c: &Code, device: &str) -> AppResult<()> {
    let role = format!("{:?}", c.role).to_lowercase();
    let body = serde_json::json!({
        "title": format!("claim {}", c.id),
        "body": format!("device: {device}\nrole: {role}\nversion: {}", env!("CARGO_PKG_VERSION")),
        "labels": ["claim"],
    });
    http.post(format!("https://api.github.com/repos/{REPO}/issues"))
        .header("Authorization", format!("Bearer {tok}"))
        .header("User-Agent", "viento-client")
        .header("Accept", "application/vnd.github+json")
        .json(&body)
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}

/// Enter a code on this PC. A code of a lower role than the current one is refused.
pub async fn activate(http: &Client, app_data: &Path, code: &str, device: &str) -> AppResult<Activation> {
    let c = parse(code)?;
    if revoked(http).await.contains(&c.id) {
        return Err(AppError::Other("code_revoked".into()));
    }
    if let Some(cur) = load(app_data) {
        if cur.device == device && cur.role > c.role && parse(&cur.code).is_ok() {
            return Err(AppError::Other("code_lower_role".into()));
        }
    }
    if let Some(tok) = token() {
        match claimed_by(http, tok, &c.id).await? {
            Some(owner) if owner != device => return Err(AppError::Other("code_used".into())),
            Some(_) => {}
            None => claim(http, tok, &c, device).await?,
        }
    }
    let a = Activation {
        code: code.trim().to_string(),
        role: c.role,
        id: c.id,
        device: device.to_string(),
        activated: now(),
    };
    save(app_data, &a)?;
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn make(sk: &SigningKey, role: u8) -> String {
        let mut msg = vec![1u8, role, 1, 2, 3, 4, 5, 6];
        msg.extend_from_slice(&1_765_000_000u32.to_be_bytes());
        let sig = sk.sign(&msg);
        msg.extend_from_slice(&sig.to_bytes());
        format!("VNT-{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(msg))
    }

    #[test]
    fn signed_code_parses_and_forgery_fails() {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = sk.verifying_key().to_bytes();
        let code = make(&sk, 2);
        let c = parse_with(&code, &pk).unwrap();
        assert_eq!(c.role, Role::Developer);
        assert_eq!(c.id, "010203040506");
        // other key = forged
        let other = SigningKey::from_bytes(&[9u8; 32]);
        assert!(parse_with(&make(&other, 2), &pk).is_err());
        // tampered role byte
        let mut raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(&code[4..]).unwrap();
        raw[1] = 0;
        let t = format!("VNT-{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw));
        assert!(parse_with(&t, &pk).is_err());
        assert!(Role::Developer > Role::Tester && Role::Tester > Role::Normal);
    }

    #[test]
    fn device_hash_is_stable() {
        let dir = std::env::temp_dir().join(format!("viento-dev-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(device_hash(&dir), device_hash(&dir));
        assert_eq!(device_hash(&dir).len(), 32);
        assert_eq!(hash("AB"), hash("ab"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod real_key {
    /// `VIENTO_TEST_CODE=VNT-... cargo test invite` checks a code made with tools/invite.mjs.
    #[test]
    fn env_code_parses_with_embedded_key() {
        if let Ok(c) = std::env::var("VIENTO_TEST_CODE") {
            let p = super::parse(&c).expect("code must verify with the embedded public key");
            println!("role {:?} id {}", p.role, p.id);
        }
    }
}

#[cfg(test)]
mod flow {
    use super::*;

    /// Full flow with a real code: activate -> active for that account only -> upgrade rules.
    /// `VIENTO_TEST_CODE2=VNT-... cargo test invite::flow` (a throwaway normal code).
    #[test]
    fn activate_then_status() {
        let Ok(code) = std::env::var("VIENTO_TEST_CODE2") else { return };
        let dir = std::env::temp_dir().join(format!("viento-invite-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let http = Client::new();
        let uuid = device_hash(&dir);
        // nothing saved yet
        assert!(!status(&dir, &uuid, &[]).active);
        let a = tauri::async_runtime::block_on(activate(&http, &dir, &code, &uuid)).unwrap();
        assert_eq!(a.role, Role::Normal);
        let s = status(&dir, &uuid, &[]);
        assert!(s.active, "must unlock right after activation");
        assert_eq!(s.role, Some(Role::Normal));
        // copied to another PC -> locked
        let s = status(&dir, "ffffffffffffffffffffffffffffffff", &[]);
        assert_eq!(s.reason.as_deref(), Some("other_pc"));
        // revoked -> locked
        let s = status(&dir, &uuid, &[a.id.clone()]);
        assert_eq!(s.reason.as_deref(), Some("revoked"));
        // garbage code refused, saved activation untouched
        assert!(tauri::async_runtime::block_on(activate(&http, &dir, "VNT-abc", &uuid)).is_err());
        assert!(status(&dir, &uuid, &[]).active);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
