// Saved servers (servers.json in the data folder) and Server List Ping (Minecraft 1.7+ protocol).

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Serialize, Deserialize, Clone)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub address: String,
}

pub fn load(data_dir: &Path) -> Vec<Server> {
    std::fs::read_to_string(data_dir.join("servers.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(data_dir: &Path, list: &[Server]) -> AppResult<()> {
    std::fs::create_dir_all(data_dir).map_err(|e| AppError::Storage(e.to_string()))?;
    std::fs::write(data_dir.join("servers.json"), serde_json::to_vec_pretty(list).unwrap()).map_err(|e| AppError::Storage(e.to_string()))
}

/// "host", "host:port" -> (host, port). Default port 25565.
pub fn split_address(addr: &str) -> AppResult<(String, u16)> {
    let a = addr.trim();
    if a.is_empty() || a.contains(char::is_whitespace) || a.len() > 255 {
        return Err(AppError::Other("invalid server address".into()));
    }
    match a.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => Ok((h.to_string(), p.parse().map_err(|_| AppError::Other("invalid port".into()))?)),
        _ => Ok((a.to_string(), 25565)),
    }
}

#[derive(Serialize)]
pub struct Status {
    pub online: bool,
    pub players: Option<u32>,
    pub max_players: Option<u32>,
    pub version: Option<String>,
    pub motd: Option<String>,
    pub ping_ms: Option<u64>,
}

fn write_varint(buf: &mut Vec<u8>, mut v: i32) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v = ((v as u32) >> 7) as i32;
        if v != 0 {
            b |= 0x80;
        }
        buf.push(b);
        if v == 0 {
            break;
        }
    }
}

async fn read_varint(s: &mut TcpStream) -> AppResult<i32> {
    let mut result = 0i32;
    for i in 0..5 {
        let b = s.read_u8().await.map_err(|e| AppError::Network(e.to_string()))?;
        result |= ((b & 0x7f) as i32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(result);
        }
    }
    Err(AppError::Network("bad varint".into()))
}

fn motd_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(o) => {
            let mut s = o.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
            if let Some(extra) = o.get("extra").and_then(|e| e.as_array()) {
                for e in extra {
                    s.push_str(&motd_text(e));
                }
            }
            s
        }
        serde_json::Value::Array(a) => a.iter().map(motd_text).collect(),
        _ => String::new(),
    }
}

/// Strips § formatting codes.
fn strip_codes(s: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        if skip {
            skip = false;
            continue;
        }
        if c == '§' {
            skip = true;
            continue;
        }
        out.push(c);
    }
    out
}

async fn ping_inner(host: &str, port: u16) -> AppResult<Status> {
    let start = Instant::now();
    let mut s = TcpStream::connect((host, port)).await.map_err(|e| AppError::Network(e.to_string()))?;
    let ping_ms = start.elapsed().as_millis() as u64;

    // Handshake (next state = status), then status request.
    let mut data = vec![0x00];
    write_varint(&mut data, -1); // protocol version: unknown
    write_varint(&mut data, host.len() as i32);
    data.extend_from_slice(host.as_bytes());
    data.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut data, 1);
    let mut packet = vec![];
    write_varint(&mut packet, data.len() as i32);
    packet.extend(data);
    packet.extend_from_slice(&[0x01, 0x00]);
    s.write_all(&packet).await.map_err(|e| AppError::Network(e.to_string()))?;

    let _len = read_varint(&mut s).await?;
    let _id = read_varint(&mut s).await?;
    let str_len = read_varint(&mut s).await?;
    if !(0..=262_144).contains(&str_len) {
        return Err(AppError::Network("status too large".into()));
    }
    let mut buf = vec![0u8; str_len as usize];
    s.read_exact(&mut buf).await.map_err(|e| AppError::Network(e.to_string()))?;
    let json: serde_json::Value = serde_json::from_slice(&buf).map_err(|e| AppError::Network(e.to_string()))?;

    Ok(Status {
        online: true,
        players: json.pointer("/players/online").and_then(|v| v.as_u64()).map(|v| v as u32),
        max_players: json.pointer("/players/max").and_then(|v| v.as_u64()).map(|v| v as u32),
        version: json.pointer("/version/name").and_then(|v| v.as_str()).map(strip_codes),
        motd: json.get("description").map(|d| strip_codes(&motd_text(d))).map(|m| m.trim().to_string()),
        ping_ms: Some(ping_ms),
    })
}

pub async fn ping(address: &str) -> Status {
    let offline = Status { online: false, players: None, max_players: None, version: None, motd: None, ping_ms: None };
    let Ok((host, port)) = split_address(address) else { return offline };
    match tokio::time::timeout(Duration::from_secs(5), ping_inner(&host, port)).await {
        Ok(Ok(s)) => s,
        _ => offline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_and_varint() {
        assert_eq!(split_address("play.example.net").unwrap(), ("play.example.net".into(), 25565));
        assert_eq!(split_address("1.2.3.4:25570").unwrap(), ("1.2.3.4".into(), 25570));
        assert!(split_address("bad host").is_err());
        let mut b = vec![];
        write_varint(&mut b, 300);
        assert_eq!(b, vec![0xac, 0x02]);
        let mut b = vec![];
        write_varint(&mut b, -1);
        assert_eq!(b.len(), 5);
        assert_eq!(strip_codes("§aHello §lWorld"), "Hello World");
    }
}
