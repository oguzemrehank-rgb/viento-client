// Builds the Java command line from the version JSON and starts the game.

use crate::error::{AppError, AppResult};
use crate::mojang::{rules_allow, Arg, ArgValue, Installed, Layout};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub struct Player {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
}

pub struct LaunchOptions {
    pub instance: String,
    pub ram_mb: u32,
    pub extra_jvm_args: String,
    /// Join this server right after start ("host" or "host:port").
    pub server: Option<String>,
}

/// Whether the version supports --quickPlayMultiplayer (1.20+).
fn has_quick_play(args: &[Arg]) -> bool {
    args.iter().any(|a| match a {
        Arg::Ruled { rules, .. } => rules
            .iter()
            .any(|r| r.features.as_ref().map(|f| f.contains_key("is_quick_play_multiplayer")).unwrap_or(false)),
        _ => false,
    })
}

fn expand(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = s.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}

fn collect(args: &[Arg], features: &HashMap<&str, bool>, vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = vec![];
    for a in args {
        match a {
            Arg::Plain(s) => out.push(expand(s, vars)),
            Arg::Ruled { rules, value } => {
                if rules_allow(&Some(rules.clone()), features) {
                    match value {
                        ArgValue::One(s) => out.push(expand(s, vars)),
                        ArgValue::Many(v) => out.extend(v.iter().map(|s| expand(s, vars))),
                    }
                }
            }
        }
    }
    out
}

pub fn build_command(
    layout: &Layout,
    inst: &Installed,
    player: &Player,
    opts: &LaunchOptions,
) -> AppResult<(PathBuf, Vec<String>, PathBuf)> {
    let v = &inst.version;
    let game_dir = layout.instance(&opts.instance);
    let natives_dir = layout.natives(&v.id);
    let tmp_dir = layout.tmp();
    for d in [&game_dir, &natives_dir, &tmp_dir] {
        std::fs::create_dir_all(d).map_err(|e| AppError::Storage(e.to_string()))?;
    }

    let mut cp: Vec<String> = inst.libs.classpath.iter().map(|(_, p)| p.to_string_lossy().into_owned()).collect();
    if !inst.skip_client_jar {
        cp.push(layout.version_jar(&v.id).to_string_lossy().into_owned());
    }

    let s = |p: &PathBuf| p.to_string_lossy().into_owned();
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", player.name.clone());
    vars.insert("auth_uuid", player.uuid.clone());
    vars.insert("auth_access_token", player.access_token.clone());
    vars.insert("auth_xuid", "0".into());
    vars.insert("clientid", String::new());
    vars.insert("user_type", "msa".into());
    vars.insert("user_properties", "{}".into());
    vars.insert("version_name", inst.launch_id.clone());
    vars.insert("version_type", v.kind.clone());
    vars.insert("game_directory", s(&game_dir));
    vars.insert("assets_root", s(&layout.assets()));
    vars.insert("game_assets", s(&layout.assets()));
    vars.insert("assets_index_name", v.asset_index.id.clone());
    vars.insert("natives_directory", s(&natives_dir));
    vars.insert("library_directory", s(&layout.libraries()));
    vars.insert("classpath_separator", ";".into());
    vars.insert("classpath", cp.join(";"));
    vars.insert("launcher_name", "viento-client".into());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").into());

    // No demo mode, no custom resolution. Quick play only when joining a server.
    let mut features: HashMap<&str, bool> = HashMap::new();
    let quick = opts.server.is_some() && v.arguments.as_ref().map(|a| has_quick_play(&a.game)).unwrap_or(false);
    if let Some(addr) = &opts.server {
        if quick {
            features.insert("is_quick_play_multiplayer", true);
            vars.insert("quickPlayMultiplayer", addr.clone());
        }
    }

    let mut args: Vec<String> = vec![
        format!("-Xmx{}M", opts.ram_mb),
        "-Xms512M".into(),
        // Keep Java temp files on an ASCII path and avoid locale bugs (e.g. Turkish dotted i).
        format!("-Djava.io.tmpdir={}", s(&tmp_dir)),
        "-Dfile.encoding=UTF-8".into(),
        "-Duser.language=en".into(),
        "-Duser.country=US".into(),
    ];
    args.extend(opts.extra_jvm_args.split_whitespace().map(String::from));

    match &v.arguments {
        Some(a) if !a.jvm.is_empty() => args.extend(collect(&a.jvm, &features, &vars)),
        _ => {
            args.push(format!("-Djava.library.path={}", s(&natives_dir)));
            args.push("-cp".into());
            args.push(cp.join(";"));
        }
    }

    if let Some(lc) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let path = layout.assets().join("log_configs").join(&lc.file.id);
        args.push(lc.argument.replace("${path}", &s(&path)));
    }

    args.push(v.main_class.clone());

    match (&v.arguments, &v.minecraft_arguments) {
        (Some(a), _) if !a.game.is_empty() => args.extend(collect(&a.game, &features, &vars)),
        (_, Some(legacy)) => args.extend(legacy.split_whitespace().map(|x| expand(x, &vars))),
        _ => {}
    }
    // Older versions: --server/--port.
    if let (Some(addr), false) = (&opts.server, quick) {
        let (host, port) = crate::servers::split_address(addr)?;
        args.extend(["--server".to_string(), host, "--port".to_string(), port.to_string()]);
    }

    Ok((inst.java.clone(), args, game_dir))
}

/// Starts the game and streams its log to the UI ("game-log" / "game-exit" events).
/// `profile_dir`: mod list history gets the exit result (crate::modlist).
pub fn spawn(app: AppHandle, java: PathBuf, args: Vec<String>, cwd: PathBuf, profile_dir: Option<PathBuf>) -> AppResult<u32> {
    let mut cmd = Command::new(&java);
    cmd.args(&args).current_dir(&cwd).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().map_err(|e| AppError::Other(format!("cannot start Java: {e}")))?;
    let pid = child.id().unwrap_or(0);

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let a1 = app.clone();
    if let Some(out) = stdout {
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = a1.emit("game-log", l);
            }
        });
    }
    let a2 = app.clone();
    if let Some(err) = stderr {
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = a2.emit("game-log", l);
            }
        });
    }
    tauri::async_runtime::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code()).unwrap_or(-1);
        if let Some(d) = profile_dir {
            let _ = tokio::task::spawn_blocking(move || crate::modlist::record_exit(&d, code)).await;
        }
        let _ = app.emit("game-exit", code);
        crate::rpc::send(crate::rpc::Msg::Idle);
    });
    Ok(pid)
}
