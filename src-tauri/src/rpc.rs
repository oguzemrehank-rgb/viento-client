// Discord Rich Presence over Discord's local IPC pipe (\\.\pipe\discord-ipc-N). No extra crate.
// Shows "Playing 1.21.4 Fabric" while the game runs and "In the launcher" otherwise.
// Disabled while DISCORD_APP_ID is empty or the player turns it off in Settings.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Discord Developer Portal -> Applications -> "Viento Client" -> Application ID.
pub const DISCORD_APP_ID: &str = "1576985728557125823";
const DISCORD_INVITE: &str = "https://discord.gg/wqxzdGCrwm";
const WEBSITE: &str = "https://github.com/oguzemrehank-rgb/viento-client";

pub enum Msg {
    Enabled(bool),
    Playing { mc: String, loader: String, profile: String },
    Idle,
}

static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();

pub fn send(m: Msg) {
    if let Some(tx) = TX.get() {
        let _ = tx.lock().map(|t| t.send(m));
    }
}

pub fn start(enabled: bool) {
    let (tx, rx) = mpsc::channel::<Msg>();
    if TX.set(Mutex::new(tx)).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let mut enabled = enabled;
        let mut activity = idle_activity();
        let mut conn: Option<std::fs::File> = None;
        let mut dirty = true;
        loop {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(Msg::Enabled(on)) => {
                    enabled = on;
                    if !on {
                        conn = None; // closing the pipe clears the status
                    }
                    dirty = true;
                }
                Ok(Msg::Playing { mc, loader, profile }) => {
                    activity = playing_activity(&mc, &loader, &profile);
                    dirty = true;
                }
                Ok(Msg::Idle) => {
                    activity = idle_activity();
                    dirty = true;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if !enabled || DISCORD_APP_ID.is_empty() {
                continue;
            }
            // Discord may start after the launcher: retry the connection on every tick.
            if conn.is_none() {
                conn = connect();
                dirty = conn.is_some();
            }
            if dirty {
                if let Some(c) = conn.as_mut() {
                    if set_activity(c, &activity).is_err() {
                        conn = None;
                    } else {
                        dirty = false;
                    }
                }
            }
        }
    });
}

fn idle_activity() -> Value {
    json!({
        "details": "In the launcher",
        "assets": { "large_image": "logo", "large_text": "Viento Client" },
        "buttons": [{ "label": "Discord", "url": DISCORD_INVITE }, { "label": "Viento Client", "url": WEBSITE }]
    })
}

fn playing_activity(mc: &str, loader: &str, profile: &str) -> Value {
    let loader = match loader {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "neoforge" => "NeoForge",
        "forge" => "Forge",
        _ => "Vanilla",
    };
    json!({
        "details": format!("Playing {mc} {loader}"),
        "state": profile,
        "timestamps": { "start": crate::profiles::now() },
        "assets": { "large_image": "logo", "large_text": "Viento Client" },
        "buttons": [{ "label": "Discord", "url": DISCORD_INVITE }, { "label": "Viento Client", "url": WEBSITE }]
    })
}

fn write_frame(c: &mut std::fs::File, op: u32, payload: &Value) -> std::io::Result<()> {
    let data = payload.to_string().into_bytes();
    let mut buf = Vec::with_capacity(8 + data.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
    buf.extend_from_slice(&data);
    c.write_all(&buf)?;
    c.flush()
}

fn read_frame(c: &mut std::fs::File) -> std::io::Result<(u32, Value)> {
    let mut head = [0u8; 8];
    c.read_exact(&mut head)?;
    let op = u32::from_le_bytes(head[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize;
    if len > 1 << 20 {
        return Err(std::io::Error::other("frame too large"));
    }
    let mut body = vec![0u8; len];
    c.read_exact(&mut body)?;
    Ok((op, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

fn connect() -> Option<std::fs::File> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        let Ok(mut c) = std::fs::OpenOptions::new().read(true).write(true).open(&path) else { continue };
        if write_frame(&mut c, 0, &json!({ "v": 1, "client_id": DISCORD_APP_ID })).is_err() {
            continue;
        }
        // Expect READY (op 1, evt READY); op 2 = close (wrong id etc.).
        match read_frame(&mut c) {
            Ok((1, v)) if v["evt"] == "READY" => return Some(c),
            _ => continue,
        }
    }
    None
}

fn set_activity(c: &mut std::fs::File, activity: &Value) -> std::io::Result<()> {
    let nonce = format!("{}-{}", crate::profiles::now(), crate::profiles::new_id());
    write_frame(
        c,
        1,
        &json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": activity }, "nonce": nonce }),
    )?;
    let (op, _) = read_frame(c)?;
    if op == 2 {
        return Err(std::io::Error::other("discord closed the connection"));
    }
    Ok(())
}

/// Dev-only: connect once and show the "playing" status for a few seconds.
#[cfg(debug_assertions)]
pub fn selftest() -> String {
    let Some(mut c) = connect() else { return "no Discord connection (is Discord running?)".into() };
    match set_activity(&mut c, &playing_activity("1.21.4", "fabric", "Selftest")) {
        Ok(()) => {
            std::thread::sleep(Duration::from_secs(15));
            "activity set".into()
        }
        Err(e) => format!("set_activity failed: {e}"),
    }
}
