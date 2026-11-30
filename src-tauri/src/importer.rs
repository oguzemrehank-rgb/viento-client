// Import profiles from other launchers. Files are COPIED (sources are never modified) and
// account/token files are never read. Formats: see docs/ROADMAP.md (stage 2).

use crate::error::{AppError, AppResult};
use crate::profiles::{ProfileInput, ProfileStore};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone)]
pub struct Found {
    pub source: String,
    pub name: String,
    pub mc: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub ram_mb: Option<u32>,
    /// Folder that holds mods/config/saves...
    pub game_dir: String,
    /// When true only the mods folder is meaningful (Lunar/Feather user mods).
    #[serde(default)]
    pub mods_only: bool,
}

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).map(PathBuf::from)
}
fn appdata() -> Option<PathBuf> {
    env("APPDATA")
}
fn home() -> Option<PathBuf> {
    env("USERPROFILE")
}
fn read_json(p: &Path) -> Option<serde_json::Value> {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok())
}
fn subdirs(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p)
        .map(|rd| rd.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default()
}
fn s(v: &serde_json::Value) -> Option<String> {
    v.as_str().map(String::from).filter(|x| !x.is_empty())
}
fn norm_loader(l: &str) -> String {
    let l = l.to_lowercase();
    if l.contains("neoforge") || l.contains("neoforged") {
        "neoforge".into()
    } else if l.contains("forge") {
        "forge".into()
    } else if l.contains("quilt") {
        "quilt".into()
    } else if l.contains("fabric") {
        "fabric".into()
    } else {
        "vanilla".into()
    }
}

/// Reads a Mojang-style version JSON (official launcher, TLauncher, HMCL...) to find the
/// real Minecraft version and loader.
/// "1.20.1", "1.8.9", "26.3" (year-based) - plain release ids only.
fn mc_like(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    (2..=3).contains(&parts.len())
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        // 1.x, or the year-based scheme (26.x and later)
        && (parts[0] == "1" || parts[0].parse::<u32>().map(|y| y >= 24).unwrap_or(false))
}

/// Forge libraries such as net.minecraftforge:fmlloader:1.20.1-47.4.4 carry "<mc>-<forge>".
fn forge_from_libs(libs: &[serde_json::Value]) -> Option<(String, String)> {
    libs.iter().find_map(|l| {
        let p: Vec<&str> = l["name"].as_str()?.split(':').collect();
        if p.len() >= 3 && p[0] == "net.minecraftforge" && ["forge", "fmlloader", "fmlcore", "javafmllanguage"].contains(&p[1]) {
            let (mc, v) = p[2].split_once('-')?;
            mc_like(mc).then(|| (mc.to_string(), v.to_string()))
        } else {
            None
        }
    })
}

fn game_arg(j: &serde_json::Value, key: &str) -> Option<String> {
    let args = j["arguments"]["game"].as_array()?;
    let i = args.iter().position(|a| a.as_str() == Some(key))?;
    args.get(i + 1).and_then(s)
}

/// Real Minecraft version of a (possibly standalone) version JSON.
fn guess_mc(j: &serde_json::Value, id: &str, libs: &[serde_json::Value]) -> Option<String> {
    let lib_ver = |group: &str, art: &str| {
        libs.iter().find_map(|l| {
            let n = l["name"].as_str()?;
            let p: Vec<&str> = n.split(':').collect();
            (p.len() >= 3 && p[0] == group && p[1] == art).then(|| p[2].to_string())
        })
    };
    let candidates = [
        s(&j["inheritsFrom"]),
        s(&j["jar"]),
        game_arg(j, "--fml.mcVersion"),
        lib_ver("net.fabricmc", "intermediary"),
        lib_ver("org.quiltmc", "hashed"),
        forge_from_libs(libs).map(|(mc, _)| mc),
        id.rsplit(['-', ' ']).next().map(String::from),
        Some(id.to_string()),
    ];
    candidates.into_iter().flatten().find(|c| mc_like(c))
}

fn from_version_json(versions: &Path, id: &str) -> Option<(String, String, Option<String>)> {
    let j = read_json(&versions.join(id).join(format!("{id}.json")))?;
    let libs = j["libraries"].as_array().cloned().unwrap_or_default();
    let mc = guess_mc(&j, id, &libs)?;
    // Modern Forge / NeoForge announce themselves in the game arguments.
    if let Some(v) = game_arg(&j, "--fml.neoForgeVersion") {
        return Some((mc, "neoforge".into(), Some(v)));
    }
    if let Some(v) = game_arg(&j, "--fml.forgeVersion") {
        return Some((mc, "forge".into(), Some(v)));
    }
    if let Some((_, v)) = forge_from_libs(&libs) {
        return Some((mc, "forge".into(), Some(v)));
    }
    for l in &libs {
        let name = l["name"].as_str().unwrap_or("");
        let parts: Vec<&str> = name.split(':').collect();
        if parts.len() < 3 {
            continue;
        }
        let ver = parts[2].to_string();
        match (parts[0], parts[1]) {
            ("net.fabricmc", "fabric-loader") => return Some((mc, "fabric".into(), Some(ver))),
            ("org.quiltmc", "quilt-loader") => return Some((mc, "quilt".into(), Some(ver))),
            ("net.neoforged", "neoforge") => return Some((mc, "neoforge".into(), Some(ver))),
            ("net.minecraftforge", "forge") => {
                let v = ver.strip_prefix(&format!("{mc}-")).unwrap_or(&ver).to_string();
                return Some((mc, "forge".into(), Some(v)));
            }
            _ => {}
        }
    }
    // Old Forge (LaunchWrapper): FMLTweaker in the legacy argument string.
    if j["minecraftArguments"].as_str().map(|a| a.contains("FMLTweaker")).unwrap_or(false) {
        return Some((mc, "forge".into(), None));
    }
    Some((mc, "vanilla".into(), None))
}

fn xmx_mb(args: &str) -> Option<u32> {
    let a = args.split_whitespace().find(|a| a.starts_with("-Xmx"))?;
    let v = a.trim_start_matches("-Xmx").to_lowercase();
    if let Some(g) = v.strip_suffix('g') {
        g.parse::<u32>().ok().map(|x| x * 1024)
    } else if let Some(m) = v.strip_suffix('m') {
        m.parse().ok()
    } else {
        None
    }
}

// ------------------------------------------------------------ launchers

fn official(out: &mut Vec<Found>) {
    let Some(mc_root) = appdata().map(|a| a.join(".minecraft")) else { return };
    for file in ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"] {
        let Some(j) = read_json(&mc_root.join(file)) else { continue };
        let Some(profiles) = j["profiles"].as_object() else { continue };
        for (_, p) in profiles {
            let id = s(&p["lastVersionId"]).unwrap_or_default();
            if id.is_empty() || id.starts_with("latest-") {
                continue;
            }
            let Some((mc, loader, lv)) = from_version_json(&mc_root.join("versions"), &id) else { continue };
            let game_dir = s(&p["gameDir"]).map(PathBuf::from).unwrap_or_else(|| mc_root.clone());
            out.push(Found {
                source: "Minecraft Launcher".into(),
                name: s(&p["name"]).unwrap_or_else(|| id.clone()),
                mc,
                loader,
                loader_version: lv,
                ram_mb: p["javaArgs"].as_str().and_then(xmx_mb),
                game_dir: game_dir.to_string_lossy().into(),
                mods_only: false,
            });
        }
    }
}

/// Prism / MultiMC / PolyMC share the instance.cfg + mmc-pack.json format.
fn mmc_like(source: &str, root: &Path, out: &mut Vec<Found>) {
    for inst in subdirs(&root.join("instances")) {
        let cfg = std::fs::read_to_string(inst.join("instance.cfg")).unwrap_or_default();
        if cfg.is_empty() {
            continue;
        }
        let get = |k: &str| {
            cfg.lines()
                .find_map(|l| l.strip_prefix(&format!("{k}=")).map(|v| v.trim().to_string()))
                .filter(|v| !v.is_empty())
        };
        let Some(pack) = read_json(&inst.join("mmc-pack.json")) else { continue };
        let mut mc = None;
        let mut loader = ("vanilla".to_string(), None);
        for c in pack["components"].as_array().cloned().unwrap_or_default() {
            let uid = c["uid"].as_str().unwrap_or("");
            let ver = s(&c["version"]);
            match uid {
                "net.minecraft" => mc = ver,
                "net.fabricmc.fabric-loader" => loader = ("fabric".into(), ver),
                "org.quiltmc.quilt-loader" => loader = ("quilt".into(), ver),
                "net.neoforged" => loader = ("neoforge".into(), ver),
                "net.minecraftforge" => loader = ("forge".into(), ver),
                _ => {}
            }
        }
        let Some(mc) = mc else { continue };
        let game = if inst.join("minecraft").is_dir() { inst.join("minecraft") } else { inst.join(".minecraft") };
        let ram = if get("OverrideMemory").as_deref() == Some("true") { get("MaxMemAlloc").and_then(|v| v.parse().ok()) } else { None };
        out.push(Found {
            source: source.into(),
            name: get("name").unwrap_or_else(|| inst.file_name().unwrap().to_string_lossy().into()),
            mc,
            loader: loader.0,
            loader_version: loader.1,
            ram_mb: ram,
            game_dir: game.to_string_lossy().into(),
            mods_only: false,
        });
    }
}

fn modrinth_app(out: &mut Vec<Found>) {
    let Some(ad) = appdata() else { return };
    for root in [ad.join("ModrinthApp"), ad.join("com.modrinth.theseus")] {
        let db = root.join("app.db");
        let profiles_dir = root.join("profiles");
        let mut found_db = false;
        if db.is_file() {
            // Copy the DB (+WAL) so the running app's lock does not matter.
            let tmp = std::env::temp_dir().join(format!("viento-mr-{}.db", crate::profiles::new_id()));
            if std::fs::copy(&db, &tmp).is_ok() {
                let _ = std::fs::copy(root.join("app.db-wal"), tmp.with_extension("db-wal"));
                if let Ok(conn) = rusqlite::Connection::open_with_flags(&tmp, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
                    let has = |t: &str| {
                        conn.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [t], |r| r.get::<_, i64>(0))
                            .unwrap_or(0)
                            > 0
                    };
                    let sql = if has("profiles") {
                        Some("SELECT path, name, game_version, mod_loader, mod_loader_version, override_mc_memory_max FROM profiles")
                    } else if has("instances") && has("instance_content_sets") {
                        Some("SELECT i.path, i.name, c.game_version, c.loader, c.loader_version, NULL FROM instances i JOIN instance_content_sets c ON c.id = i.applied_content_set_id")
                    } else {
                        None
                    };
                    if let Some(sql) = sql {
                        if let Ok(mut st) = conn.prepare(sql) {
                            let rows = st.query_map([], |r| {
                                Ok((
                                    r.get::<_, String>(0)?,
                                    r.get::<_, String>(1)?,
                                    r.get::<_, String>(2)?,
                                    r.get::<_, Option<String>>(3)?,
                                    r.get::<_, Option<String>>(4)?,
                                    r.get::<_, Option<i64>>(5)?,
                                ))
                            });
                            if let Ok(rows) = rows {
                                for (path, name, mc, loader, lv, mem) in rows.flatten() {
                                    found_db = true;
                                    out.push(Found {
                                        source: "Modrinth App".into(),
                                        name,
                                        mc,
                                        loader: norm_loader(loader.as_deref().unwrap_or("vanilla")),
                                        loader_version: lv.filter(|v| !v.is_empty() && v != "stable" && v != "latest"),
                                        ram_mb: mem.map(|m| m as u32),
                                        game_dir: profiles_dir.join(&path).to_string_lossy().into(),
                                        mods_only: false,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        }
        if !found_db {
            // Old versions: profiles\<path>\profile.json
            for p in subdirs(&profiles_dir) {
                let Some(j) = read_json(&p.join("profile.json")) else { continue };
                let m = &j["metadata"];
                let Some(mc) = s(&m["game_version"]) else { continue };
                out.push(Found {
                    source: "Modrinth App".into(),
                    name: s(&m["name"]).unwrap_or_else(|| p.file_name().unwrap().to_string_lossy().into()),
                    mc,
                    loader: norm_loader(m["loader"].as_str().unwrap_or("vanilla")),
                    loader_version: s(&m["loader_version"]["id"]),
                    ram_mb: j["memory"]["maximum"].as_u64().map(|v| v as u32),
                    game_dir: p.to_string_lossy().into(),
                    mods_only: false,
                });
            }
        }
    }
}

fn curseforge(out: &mut Vec<Found>) {
    let Some(h) = home() else { return };
    for root in [h.join("curseforge").join("minecraft").join("Instances"), h.join("Documents").join("curseforge").join("minecraft").join("Instances")] {
        for inst in subdirs(&root) {
            let Some(j) = read_json(&inst.join("minecraftinstance.json")) else { continue };
            let Some(mc) = s(&j["gameVersion"]) else { continue };
            let bml = &j["baseModLoader"];
            let raw = bml["name"].as_str().unwrap_or("");
            let loader = norm_loader(raw);
            // "forge-47.2.0", "neoforge-21.1.1", "fabric-0.16.14-1.20.1"
            let lv = raw.split_once('-').map(|(_, v)| v.strip_suffix(&format!("-{mc}")).unwrap_or(v).to_string());
            let ram = if j["isMemoryOverride"].as_bool() == Some(true) { j["allocatedMemory"].as_u64().map(|v| v as u32) } else { None };
            out.push(Found {
                source: "CurseForge".into(),
                name: s(&j["name"]).unwrap_or_else(|| inst.file_name().unwrap().to_string_lossy().into()),
                mc,
                loader: if raw.is_empty() { "vanilla".into() } else { loader },
                loader_version: if raw.is_empty() { None } else { lv },
                ram_mb: ram,
                game_dir: inst.to_string_lossy().into(),
                mods_only: false,
            });
        }
    }
}

fn atlauncher(out: &mut Vec<Found>) {
    let Some(ad) = appdata() else { return };
    for inst in subdirs(&ad.join("ATLauncher").join("instances")) {
        let Some(j) = read_json(&inst.join("instance.json")) else { continue };
        let Some(mc) = s(&j["id"]) else { continue };
        let lv = &j["launcher"]["loaderVersion"];
        out.push(Found {
            source: "ATLauncher".into(),
            name: s(&j["launcher"]["name"]).unwrap_or_else(|| inst.file_name().unwrap().to_string_lossy().into()),
            mc,
            loader: norm_loader(lv["type"].as_str().unwrap_or("vanilla")),
            loader_version: s(&lv["version"]),
            ram_mb: j["launcher"]["maximumMemory"].as_u64().map(|v| v as u32),
            game_dir: inst.to_string_lossy().into(),
            mods_only: false,
        });
    }
}

fn gdlauncher(out: &mut Vec<Found>) {
    let Some(ad) = appdata() else { return };
    // classic
    for inst in subdirs(&ad.join("gdlauncher_next").join("instances")) {
        let Some(j) = read_json(&inst.join("config.json")) else { continue };
        let Some(mc) = s(&j["loader"]["mcVersion"]) else { continue };
        out.push(Found {
            source: "GDLauncher".into(),
            name: inst.file_name().unwrap().to_string_lossy().into(),
            mc,
            loader: norm_loader(j["loader"]["loaderType"].as_str().unwrap_or("vanilla")),
            loader_version: s(&j["loader"]["loaderVersion"]),
            ram_mb: j["javaMemory"].as_u64().map(|v| v as u32),
            game_dir: inst.to_string_lossy().into(),
            mods_only: false,
        });
    }
    // Carbon
    for inst in subdirs(&ad.join("gdlauncher_carbon").join("data").join("instances")) {
        let Some(j) = read_json(&inst.join("instance.json")) else { continue };
        let gc = &j["game_configuration"];
        let Some(mc) = s(&gc["version"]["release"]).or_else(|| s(&gc["version"])) else { continue };
        let ml = gc["version"]["modloaders"].as_array().and_then(|a| a.first()).cloned().unwrap_or_default();
        out.push(Found {
            source: "GDLauncher Carbon".into(),
            name: s(&j["name"]).unwrap_or_else(|| inst.file_name().unwrap().to_string_lossy().into()),
            mc,
            loader: norm_loader(ml["type"].as_str().unwrap_or("vanilla")),
            loader_version: s(&ml["version"]),
            ram_mb: gc["memory"]["max_mb"].as_u64().map(|v| v as u32),
            game_dir: inst.join("instance").to_string_lossy().into(),
            mods_only: false,
        });
    }
}

fn xmcl(out: &mut Vec<Found>) {
    let Some(ad) = appdata() else { return };
    for root in [ad.join("xmcl"), ad.join(".xmcl")] {
        for inst in subdirs(&root.join("instances")) {
            let Some(j) = read_json(&inst.join("instance.json")) else { continue };
            let rt = &j["runtime"];
            let Some(mc) = s(&rt["minecraft"]) else { continue };
            let (loader, lv) = if let Some(v) = s(&rt["neoForged"]) {
                ("neoforge", Some(v))
            } else if let Some(v) = s(&rt["forge"]) {
                ("forge", Some(v))
            } else if let Some(v) = s(&rt["fabricLoader"]) {
                ("fabric", Some(v))
            } else if let Some(v) = s(&rt["quiltLoader"]) {
                ("quilt", Some(v))
            } else {
                ("vanilla", None)
            };
            out.push(Found {
                source: "X Minecraft Launcher".into(),
                name: s(&j["name"]).unwrap_or_else(|| inst.file_name().unwrap().to_string_lossy().into()),
                mc,
                loader: loader.into(),
                loader_version: lv,
                ram_mb: j["maxMemory"].as_u64().filter(|v| *v > 0).map(|v| v as u32),
                game_dir: inst.to_string_lossy().into(),
                mods_only: false,
            });
        }
    }
}

/// TLauncher / TL Legacy / HMCL / PCL2 / BakaXL: Mojang-style versions\<id>\ folders.
/// A version folder that has its own mods/saves is an isolated instance; otherwise the shared
/// game dir is used. Account files (TlauncherProfiles.json, ...) are never read.
fn versions_dir_launchers(out: &mut Vec<Found>) {
    let mut roots: Vec<(String, PathBuf)> = vec![];
    if let Some(ad) = appdata() {
        // TLauncher / TL Legacy keep the game dir in their properties file.
        for (name, file) in [("TLauncher", "tlauncher-2.0.properties"), ("TL Legacy", "legacy.properties")] {
            if let Ok(t) = std::fs::read_to_string(ad.join(".tlauncher").join(file)) {
                let dir = t
                    .lines()
                    .find_map(|l| l.strip_prefix("minecraft.gamedir="))
                    .map(|v| PathBuf::from(v.trim().replace("\\:", ":").replace("\\\\", "\\")))
                    .unwrap_or_else(|| ad.join(".minecraft"));
                roots.push((name.into(), dir));
            }
        }
        roots.push(("HMCL / PCL".into(), ad.join(".hmcl")));
    }
    let mut seen = std::collections::HashSet::new();
    for (source, root) in roots {
        if !seen.insert(root.clone()) {
            continue;
        }
        let versions = root.join("versions");
        for v in subdirs(&versions) {
            let id = v.file_name().unwrap().to_string_lossy().to_string();
            let isolated = v.join("mods").is_dir() || v.join("saves").is_dir();
            if !isolated {
                continue; // shared .minecraft versions are covered by the official launcher entry
            }
            let Some((mc, loader, lv)) = from_version_json(&versions, &id) else { continue };
            out.push(Found {
                source: source.clone(),
                name: id.clone(),
                mc,
                loader,
                loader_version: lv,
                ram_mb: None,
                game_dir: v.to_string_lossy().into(),
                mods_only: false,
            });
        }
    }
}

fn technic(out: &mut Vec<Found>) {
    let Some(root) = appdata().map(|a| a.join(".technic")) else { return };
    let Some(j) = read_json(&root.join("installedPacks")) else { return };
    let Some(packs) = j["installedPacks"].as_object() else { return };
    for (key, p) in packs {
        let dir = s(&p["directory"])
            .map(|d| d.replace("%MODPACKS%", &root.join("modpacks").to_string_lossy()))
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("modpacks").join(key));
        let Some(vj) = read_json(&dir.join("bin").join("version.json")) else { continue };
        let mc = s(&vj["inheritsFrom"]).or_else(|| s(&vj["id"])).unwrap_or_default();
        if mc.is_empty() {
            continue;
        }
        let forge = vj["libraries"]
            .as_array()
            .and_then(|a| a.iter().find_map(|l| l["name"].as_str().filter(|n| n.starts_with("net.minecraftforge:forge:")).map(String::from)));
        out.push(Found {
            source: "Technic".into(),
            name: s(&p["name"]).unwrap_or_else(|| key.clone()),
            mc: mc.clone(),
            loader: if forge.is_some() { "forge".into() } else { "vanilla".into() },
            loader_version: forge.and_then(|n| n.split(':').nth(2).map(|v| v.strip_prefix(&format!("{mc}-")).unwrap_or(v).to_string())),
            ram_mb: None,
            game_dir: dir.to_string_lossy().into(),
            mods_only: false,
        });
    }
}

/// Lunar: %USERPROFILE%\.lunarclient\profiles\<profile>\<major>\mods\fabric-<mc>\  (user Fabric mods)
/// Feather: %APPDATA%\.feather\user-mods\<mc>-fabric\
fn lunar_feather(out: &mut Vec<Found>) {
    if let Some(h) = home() {
        for prof in subdirs(&h.join(".lunarclient").join("profiles")) {
            for major in subdirs(&prof) {
                for m in subdirs(&major.join("mods")) {
                    let n = m.file_name().unwrap().to_string_lossy().to_string();
                    if let Some(mc) = n.strip_prefix("fabric-") {
                        out.push(Found {
                            source: "Lunar Client".into(),
                            name: format!("Lunar {} ({mc})", prof.file_name().unwrap().to_string_lossy()),
                            mc: mc.into(),
                            loader: "fabric".into(),
                            loader_version: None,
                            ram_mb: None,
                            game_dir: m.to_string_lossy().into(),
                            mods_only: true,
                        });
                    }
                }
            }
        }
    }
    if let Some(ad) = appdata() {
        for m in subdirs(&ad.join(".feather").join("user-mods")) {
            let n = m.file_name().unwrap().to_string_lossy().to_string();
            if let Some(mc) = n.strip_suffix("-fabric") {
                out.push(Found {
                    source: "Feather".into(),
                    name: format!("Feather ({mc})"),
                    mc: mc.into(),
                    loader: "fabric".into(),
                    loader_version: None,
                    ram_mb: None,
                    game_dir: m.to_string_lossy().into(),
                    mods_only: true,
                });
            }
        }
    }
}

/// Scans every supported launcher. Never fails: unknown or broken entries are skipped.
pub fn scan() -> Vec<Found> {
    let mut out = vec![];
    official(&mut out);
    if let Some(ad) = appdata() {
        let prism = env("PRISMLAUNCHER_DATA_DIR").unwrap_or_else(|| ad.join("PrismLauncher"));
        mmc_like("Prism Launcher", &prism, &mut out);
        mmc_like("PolyMC", &ad.join("PolyMC"), &mut out);
        mmc_like("MultiMC", &ad.join("MultiMC"), &mut out);
    }
    if let Some(h) = home() {
        // MultiMC is portable; common spots.
        for p in [h.join("MultiMC"), h.join("Desktop").join("MultiMC"), h.join("Downloads").join("MultiMC")] {
            mmc_like("MultiMC", &p, &mut out);
        }
    }
    modrinth_app(&mut out);
    curseforge(&mut out);
    atlauncher(&mut out);
    gdlauncher(&mut out);
    xmcl(&mut out);
    versions_dir_launchers(&mut out);
    technic(&mut out);
    lunar_feather(&mut out);
    out.retain(|f| Path::new(&f.game_dir).is_dir());
    out
}

// ------------------------------------------------------------ import

/// Folders/files copied into the new profile.
const COPY: &[&str] = &["mods", "config", "saves", "resourcepacks", "shaderpacks", "screenshots", "options.txt", "servers.dat", "optionsof.txt", "optionsshaders.txt"];

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &t)?;
        } else if e.file_name() != "session.lock" {
            std::fs::copy(e.path(), &t)?;
        }
    }
    Ok(())
}

/// Creates a Viento profile and copies the content. `loader` was already checked by the caller.
pub fn import(data_dir: &Path, f: &Found, loader: &str, loader_version: Option<String>) -> AppResult<String> {
    let src = PathBuf::from(&f.game_dir);
    let mut store = ProfileStore::open(data_dir);
    let p = store.create(ProfileInput {
        name: format!("{} ({})", f.name, f.source).chars().take(64).collect(),
        mc_version: f.mc.clone(),
        loader: loader.into(),
        loader_version,
        ram_mb: f.ram_mb.filter(|m| (1024..=32768).contains(m)),
        color: "#7c8cff".into(),
    })?;
    let dest = store.dir(&p.id);
    let r: std::io::Result<()> = (|| {
        if f.mods_only {
            return copy_dir(&src, &dest.join("mods"));
        }
        for item in COPY {
            let from = src.join(item);
            if from.is_dir() {
                copy_dir(&from, &dest.join(item))?;
            } else if from.is_file() {
                std::fs::copy(&from, dest.join(item))?;
            }
        }
        Ok(())
    })();
    if let Err(e) = r {
        let _ = store.delete(&p.id, true);
        return Err(AppError::Storage(format!("copy failed: {e}")));
    }
    Ok(p.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(norm_loader("fabric-0.16.14-1.20.1"), "fabric");
        assert_eq!(norm_loader("NeoForge"), "neoforge");
        assert_eq!(norm_loader("Forge"), "forge");
        assert_eq!(norm_loader("Neoforge"), "neoforge");
        assert_eq!(xmx_mb("-Xmx4G -XX:+UseG1GC"), Some(4096));
        assert_eq!(xmx_mb("-Xms1G -Xmx3072M"), Some(3072));
    }

    #[test]
    fn mmc_and_curseforge_formats() {
        let root = std::env::temp_dir().join(format!("viento-imp-{}", crate::profiles::new_id()));
        let inst = root.join("instances").join("My Pack");
        std::fs::create_dir_all(inst.join("minecraft").join("mods")).unwrap();
        std::fs::write(inst.join("instance.cfg"), "[General]\nname=My Pack\nOverrideMemory=true\nMaxMemAlloc=6144\n").unwrap();
        std::fs::write(
            inst.join("mmc-pack.json"),
            r#"{"formatVersion":1,"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.neoforged","version":"21.1.77"}]}"#,
        )
        .unwrap();
        let mut out = vec![];
        mmc_like("Prism Launcher", &root, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].mc.as_str(), out[0].loader.as_str(), out[0].loader_version.as_deref()), ("1.21.1", "neoforge", Some("21.1.77")));
        assert_eq!(out[0].ram_mb, Some(6144));
        assert!(out[0].game_dir.ends_with("minecraft"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
