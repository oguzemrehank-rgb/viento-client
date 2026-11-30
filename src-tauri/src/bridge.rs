// Experimental loader bridges: running mods made for another loader.
// - Sinytra Connector: Fabric mods on NeoForge (1.21+) and Forge (1.20.1).
// - Kilt: NeoForge (1.21.1) / Forge (1.20.1) mods on Fabric.
// These can break worlds, so worlds are backed up automatically (see worlds::backup_stale).

use serde::Serialize;

pub const CONNECTOR: &str = "u58R1TMW";
pub const FORGIFIED_FABRIC_API: &str = "Aqlf1Shp";
pub const KILT: &str = "t87XZEqv";

#[derive(Serialize, Clone)]
pub struct Bridge {
    /// "connector" | "kilt"
    pub name: &'static str,
    pub host: String,
    pub guest: &'static str,
    /// Modrinth projects that must be installed with the host loader first.
    pub requires: Vec<&'static str>,
}

/// The bridge that could serve this profile, if any (availability is still checked on Modrinth).
pub fn for_profile(loader: &str, mc: &str) -> Option<Bridge> {
    match loader {
        "neoforge" => Some(Bridge { name: "connector", host: loader.into(), guest: "fabric", requires: vec![CONNECTOR, FORGIFIED_FABRIC_API] }),
        "forge" if mc == "1.20.1" => Some(Bridge { name: "connector", host: loader.into(), guest: "fabric", requires: vec![CONNECTOR, FORGIFIED_FABRIC_API] }),
        "fabric" => Some(Bridge { name: "kilt", host: loader.into(), guest: if mc == "1.20.1" { "forge" } else { "neoforge" }, requires: vec![KILT] }),
        _ => None,
    }
}

/// Loader string used for search/install: "host+guest" when the bridge is on.
pub fn effective_loader(loader: &str, mc: &str, on: Option<bool>) -> String {
    match (on, for_profile(loader, mc)) {
        (Some(true), Some(b)) => format!("{}+{}", b.host, b.guest),
        _ => loader.into(),
    }
}

/// A profile counts as bridged when a bridge mod jar is in its mods folder.
pub fn is_bridged(profile_dir: &std::path::Path) -> bool {
    let Ok(rd) = std::fs::read_dir(profile_dir.join("mods")) else { return false };
    rd.filter_map(Result::ok).any(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        n.ends_with(".jar") && (n.starts_with("connector-") || n.starts_with("kilt-") || n.starts_with("kilt_"))
    })
}
