// Crash assistant: reads the crash report, latest.log and JVM hs_err files of a profile,
// recognises known problems and proposes fixes the UI can apply with one click.
// Problems are returned as ids + params; the UI translates them (i18n crash.rules.<id>).

use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Serialize, Clone)]
pub struct FileRef {
    /// "crash" | "log" | "hs_err"
    pub kind: String,
    pub name: String,
    pub path: String,
    pub modified: u64,
    pub size: u64,
}

#[derive(Serialize, Clone)]
pub struct Action {
    /// "install" (arg = Modrinth slug/id) | "disable" (arg = mod file name) | "ram" (arg = MB)
    /// | "reset_config" (arg = path relative to the profile) | "url" | "open" (arg = path) | "settings"
    pub kind: String,
    pub arg: String,
    /// Text shown on the button (mod name, file name...): data, the verb comes from i18n.
    pub label: String,
}

#[derive(Serialize, Clone)]
pub struct Problem {
    pub id: String,
    /// "error" | "warn" | "info"
    pub severity: String,
    pub params: BTreeMap<String, String>,
    pub actions: Vec<Action>,
}

#[derive(Serialize)]
pub struct Analysis {
    pub crashed: bool,
    pub exit_code: Option<i32>,
    pub files: Vec<FileRef>,
    /// "Description:" line of the crash report and the first lines of the error.
    pub summary: String,
    pub problems: Vec<Problem>,
}

/// A mod jar found in the mods folder.
#[derive(Clone)]
struct ModFile {
    file: String,
    name: String,
    enabled: bool,
}

fn mtime(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file_ref(kind: &str, p: &Path) -> FileRef {
    FileRef {
        kind: kind.into(),
        name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        path: p.to_string_lossy().into_owned(),
        modified: mtime(p),
        size: std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
    }
}

fn newest(dir: &Path, filter: impl Fn(&str) -> bool) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| filter(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .max_by_key(|p| mtime(p))
}

/// Last `max` bytes of a text file (logs can be huge).
fn read_tail(p: &Path, max: u64) -> String {
    let Ok(mut f) = std::fs::File::open(p) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if len > max {
        use std::io::Seek;
        let _ = f.seek(std::io::SeekFrom::Start(len - max));
    }
    let mut buf = vec![];
    let _ = f.read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

/// mod id -> jar, read from fabric.mod.json / quilt.mod.json / (neo)forge mods.toml.
fn mod_index(profile_dir: &Path) -> HashMap<String, Vec<ModFile>> {
    let mut map: HashMap<String, Vec<ModFile>> = HashMap::new();
    let Ok(rd) = std::fs::read_dir(profile_dir.join("mods")) else { return map };
    for e in rd.filter_map(Result::ok) {
        let file = e.file_name().to_string_lossy().into_owned();
        let enabled = file.ends_with(".jar");
        if !enabled && !file.ends_with(".jar.disabled") {
            continue;
        }
        let Ok(f) = std::fs::File::open(e.path()) else { continue };
        let Ok(mut zip) = zip::ZipArchive::new(f) else { continue };
        let mut read = |name: &str| -> Option<String> {
            let mut s = String::new();
            zip.by_name(name).ok()?.read_to_string(&mut s).ok()?;
            Some(s)
        };
        let mut ids: Vec<(String, String)> = vec![];
        if let Some(j) = read("fabric.mod.json") {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&j) {
                if let Some(id) = v["id"].as_str() {
                    ids.push((id.into(), v["name"].as_str().unwrap_or(id).into()));
                }
            }
        }
        if let Some(j) = read("quilt.mod.json") {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&j) {
                if let Some(id) = v["quilt_loader"]["id"].as_str() {
                    ids.push((id.into(), v["quilt_loader"]["metadata"]["name"].as_str().unwrap_or(id).into()));
                }
            }
        }
        for toml in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
            if let Some(t) = read(toml) {
                let re = Regex::new(r#"(?m)^\s*modId\s*=\s*"([^"]+)""#).unwrap();
                let rn = Regex::new(r#"(?m)^\s*displayName\s*=\s*"([^"]+)""#).unwrap();
                let names: Vec<String> = rn.captures_iter(&t).map(|c| c[1].to_string()).collect();
                for (i, c) in re.captures_iter(&t).enumerate() {
                    let id = c[1].to_string();
                    let name = names.get(i).cloned().unwrap_or_else(|| id.clone());
                    ids.push((id, name));
                }
                break;
            }
        }
        for (id, name) in ids {
            let list = map.entry(id).or_default();
            if !list.iter().any(|m| m.file == file) {
                list.push(ModFile { file: file.clone(), name, enabled });
            }
        }
    }
    map
}

/// Modrinth slug for a mod id (most ids are the slug; a few common exceptions).
fn slug_for(id: &str) -> String {
    match id {
        "fabric" | "fabric-api-base" => "fabric-api".into(),
        "cloth_config" | "cloth-config2" => "cloth-config".into(),
        "architectury" => "architectury-api".into(),
        "yet_another_config_lib_v3" | "yet-another-config-lib" | "yacl" => "yacl".into(),
        "geckolib" | "geckolib3" => "geckolib".into(),
        "owo" => "owo-lib".into(),
        "forgeconfigapiport" => "forge-config-api-port".into(),
        "kotlinforforge" => "kotlin-for-forge".into(),
        "fabric_language_kotlin" | "fabric-language-kotlin" => "fabric-language-kotlin".into(),
        "puzzleslib" => "puzzles-lib".into(),
        "balm" | "balm-fabric" | "balm-neoforge" | "balm-forge" => "balm".into(),
        "curios" => "curios".into(),
        "trinkets" => "trinkets".into(),
        _ => id.replace('_', "-"),
    }
}

/// Ids that are not mods one can download (the game itself, the loader, Java).
fn not_a_mod(id: &str) -> bool {
    matches!(id, "minecraft" | "java" | "fabricloader" | "quilt_loader" | "forge" | "neoforge" | "fml" | "javafml")
}

struct Ctx<'a> {
    mods: &'a HashMap<String, Vec<ModFile>>,
    problems: Vec<Problem>,
    seen: std::collections::HashSet<String>,
}

impl Ctx<'_> {
    fn push(&mut self, id: &str, severity: &str, params: &[(&str, String)], actions: Vec<Action>) {
        let key = format!("{id}|{}", params.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join("|"));
        if !self.seen.insert(key) {
            return;
        }
        self.problems.push(Problem {
            id: id.into(),
            severity: severity.into(),
            params: params.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
            actions,
        });
    }

    fn name_of(&self, id: &str) -> String {
        self.mods.get(id).and_then(|v| v.first()).map(|m| m.name.clone()).unwrap_or_else(|| id.to_string())
    }

    /// "Disable <mod>" buttons for every enabled jar of a mod id.
    fn disable(&self, id: &str) -> Vec<Action> {
        self.mods
            .get(id)
            .map(|v| {
                v.iter()
                    .filter(|m| m.enabled)
                    .map(|m| Action { kind: "disable".into(), arg: m.file.clone(), label: m.name.clone() })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn install(&self, id: &str) -> Vec<Action> {
        if not_a_mod(id) {
            return vec![];
        }
        vec![Action { kind: "install".into(), arg: slug_for(id), label: id.to_string() }]
    }
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("bad crash regex"))
}

/// Pulls the mod id out of "sodium", "'Sodium' (sodium)" or "mod 'Sodium' (sodium)".
fn dep_id(s: &str) -> String {
    static P: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = re(&P, r"\(([\w.\-]+)\)\s*$").captures(s.trim()) {
        return c[1].to_string();
    }
    s.trim().trim_start_matches("mod ").trim_matches('\'').split_whitespace().next().unwrap_or("").to_string()
}

fn rules(text: &str, hs_err: &str, exit_code: Option<i32>, ctx: &mut Ctx, ram_mb: u32) {
    // ---- Fabric / Quilt dependency resolution
    static MISSING: OnceLock<Regex> = OnceLock::new();
    for c in re(&MISSING, r"Mod '([^']+)' \(([\w.\-]+)\)[^\n]*? requires [^\n]*? of (.+?), which is missing").captures_iter(text) {
        let dep = dep_id(&c[3]);
        if dep == "minecraft" || dep == "java" {
            continue;
        }
        let acts = ctx.install(&dep);
        ctx.push("missing_dep", "error", &[("mod", c[1].to_string()), ("dep", dep.clone())], acts);
    }
    static WRONG: OnceLock<Regex> = OnceLock::new();
    for c in re(&WRONG, r"Mod '([^']+)' \(([\w.\-]+)\)[^\n]*? requires ([^\n]*?) of (.+?), but only the wrong version is present: ([^\n!]+)").captures_iter(text) {
        let dep = dep_id(&c[4]);
        let (modname, modid, need, have) = (c[1].to_string(), c[2].to_string(), c[3].trim().to_string(), c[5].trim().to_string());
        if dep == "minecraft" {
            let acts = ctx.disable(&modid);
            ctx.push("wrong_mc", "error", &[("mod", modname), ("need", need), ("have", have)], acts);
        } else if dep == "java" {
            ctx.push("java_version", "error", &[("need", need), ("mod", modname)], vec![Action { kind: "settings".into(), arg: String::new(), label: String::new() }]);
        } else if dep == "fabricloader" || dep == "quilt_loader" {
            ctx.push("loader_old", "error", &[("mod", modname), ("need", need), ("have", have)], vec![]);
        } else {
            let acts = ctx.install(&dep);
            ctx.push("wrong_dep", "error", &[("mod", modname), ("dep", dep.clone()), ("need", need), ("have", have)], acts);
        }
    }
    static INCOMPAT: OnceLock<Regex> = OnceLock::new();
    for c in re(&INCOMPAT, r"Mod '([^']+)' \(([\w.\-]+)\)[^\n]*? is incompatible with [^\n]*? of (.+?)(?:, but| \(| which is present|\n|!)").captures_iter(text) {
        let other = dep_id(&c[3]);
        let mut acts = ctx.disable(&c[2]);
        acts.extend(ctx.disable(&other));
        let other_name = ctx.name_of(&other);
        ctx.push("incompatible", "error", &[("a", c[1].to_string()), ("b", other_name)], acts);
    }
    // ---- (Neo)Forge missing dependencies
    static FORGE_DEP: OnceLock<Regex> = OnceLock::new();
    for c in re(&FORGE_DEP, r"Mod ID: '([\w.\-]+)', Requested by: '([\w.\-]+)', Expected range: '([^']*)', Actual version: '([^']*)'").captures_iter(text) {
        let (dep, by, range, actual) = (c[1].to_string(), c[2].to_string(), c[3].to_string(), c[4].to_string());
        let by_name = ctx.name_of(&by);
        if dep == "minecraft" {
            let acts = ctx.disable(&by);
            ctx.push("wrong_mc", "error", &[("mod", by_name), ("need", range), ("have", actual)], acts);
        } else if actual.contains("MISSING") {
            let acts = ctx.install(&dep);
            ctx.push("missing_dep", "error", &[("mod", by_name), ("dep", dep)], acts);
        } else {
            let acts = ctx.install(&dep);
            ctx.push("wrong_dep", "error", &[("mod", by_name), ("dep", dep), ("need", range), ("have", actual)], acts);
        }
    }
    // ---- wrong Java
    static CLASSVER: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = re(&CLASSVER, r"class file version (\d+)\.\d+\), this version of the Java Runtime only recognizes class file versions up to (\d+)").captures(text) {
        let need: u32 = c[1].parse().unwrap_or(0);
        let have: u32 = c[2].parse().unwrap_or(0);
        ctx.push(
            "java_version",
            "error",
            &[("need", format!("Java {}", need.saturating_sub(44))), ("mod", format!("Java {}", have.saturating_sub(44)))],
            vec![Action { kind: "settings".into(), arg: String::new(), label: String::new() }],
        );
    }
    // ---- memory
    if text.contains("java.lang.OutOfMemoryError") || hs_err.contains("Out of Memory Error") || hs_err.contains("Native memory allocation (malloc) failed") {
        let suggested = ((ram_mb + 2048).min(12288)).max(4096);
        ctx.push(
            "out_of_memory",
            "error",
            &[("ram", ram_mb.to_string()), ("suggested", suggested.to_string())],
            vec![Action { kind: "ram".into(), arg: suggested.to_string(), label: format!("{} GB", suggested / 1024) }],
        );
    }
    if text.contains("GL_OUT_OF_MEMORY") {
        ctx.push("vram", "warn", &[], vec![]);
    }
    // ---- mixin failures -> the mod that owns the mixin
    static MIXIN: OnceLock<Regex> = OnceLock::new();
    for c in re(&MIXIN, r"(?:Mixin apply for mod ([\w.\-]+) failed|from mod ([\w.\-]+)\]?\s*(?:->|failed|:)|Mixin \[[^\]]*?\.json:[^\]]*? from mod ([\w.\-]+)\])").captures_iter(text) {
        let id = c.get(1).or(c.get(2)).or(c.get(3)).map(|m| m.as_str().to_string()).unwrap_or_default();
        if id.is_empty() || not_a_mod(&id) {
            continue;
        }
        let name = ctx.name_of(&id);
        let acts = ctx.disable(&id);
        ctx.push("mixin", "error", &[("mod", name)], acts);
    }
    // ---- suspected mods section of the crash report
    static SUSPECT: OnceLock<Regex> = OnceLock::new();
    for c in re(&SUSPECT, r"(?m)^\s*Suspected Mods?(?:\(s\))?:\s*(.*)$").captures_iter(text) {
        let line = c[1].trim();
        if line.is_empty() || line.eq_ignore_ascii_case("None") || line.contains("NO CONFIDENCE") {
            continue;
        }
        static SID: OnceLock<Regex> = OnceLock::new();
        for m in re(&SID, r"([^,(]+?)\s*\(([\w.\-]+)\)").captures_iter(line) {
            let id = m[2].to_string();
            if not_a_mod(&id) {
                continue;
            }
            let acts = ctx.disable(&id);
            ctx.push("suspect", "warn", &[("mod", m[1].trim().to_string())], acts);
        }
    }
    // ---- broken config files
    static CONFIG: OnceLock<Regex> = OnceLock::new();
    for c in re(&CONFIG, r"(?:JsonSyntaxException|MalformedJsonException|ParsingException|ParseException|Failed to (?:load|read|parse) config)[^\n]*?(config[/\\][\w./\\\-]+\.(?:json5?|toml|properties|cfg|yml|yaml|txt))").captures_iter(text) {
        let rel = c[1].replace('\\', "/");
        ctx.push(
            "bad_config",
            "error",
            &[("file", rel.clone())],
            vec![Action { kind: "reset_config".into(), arg: rel.clone(), label: rel }],
        );
    }
    // ---- graphics driver
    let gfx = format!("{text}\n{hs_err}");
    let vendor = if Regex::new(r"(?i)atio6axx|atioglxx|amdxx|amdvlk").unwrap().is_match(&gfx) {
        Some(("AMD", "https://www.amd.com/en/support/download/drivers.html"))
    } else if Regex::new(r"(?i)nvoglv|nvwgf|nvd3dum").unwrap().is_match(&gfx) {
        Some(("NVIDIA", "https://www.nvidia.com/Download/index.aspx"))
    } else if Regex::new(r"(?i)ig\w*icd(32|64)|igxelpicd|igdumd").unwrap().is_match(&gfx) {
        Some(("Intel", "https://www.intel.com/content/www/us/en/download-center/home.html"))
    } else {
        None
    };
    let driver_text = gfx.contains("Pixel format not accelerated")
        || gfx.contains("The driver does not appear to support OpenGL")
        || gfx.contains("GLFW error 65542")
        || gfx.contains("GLFW error 65543");
    if let Some((v, url)) = vendor {
        if !hs_err.is_empty() || driver_text {
            ctx.push("gpu_driver", "error", &[("vendor", v.to_string())], vec![Action { kind: "url".into(), arg: url.into(), label: v.into() }]);
        }
    } else if driver_text {
        ctx.push("gpu_driver", "error", &[("vendor", "GPU".into())], vec![]);
    }
    // ---- OptiFine on Fabric/Quilt
    if ctx.mods.keys().any(|k| k == "optifabric") || ctx.mods.values().flatten().any(|m| m.enabled && m.file.to_lowercase().contains("optifine")) {
        if ctx.mods.contains_key("sodium") || ctx.mods.contains_key("iris") || ctx.mods.contains_key("embeddium") {
            let mut acts = vec![];
            for (id, list) in ctx.mods.iter() {
                for m in list.iter().filter(|m| m.enabled && (id == "optifabric" || m.file.to_lowercase().contains("optifine"))) {
                    acts.push(Action { kind: "disable".into(), arg: m.file.clone(), label: m.name.clone() });
                }
            }
            ctx.push("optifine", "error", &[], acts);
        }
    }
    // ---- exit codes without anything better
    if ctx.problems.is_empty() {
        match exit_code {
            Some(-1073741819) | Some(-1073740791) => ctx.push("native_crash", "warn", &[("code", exit_code.unwrap().to_string())], vec![]),
            Some(-805306369) => ctx.push("exit_805306369", "warn", &[], vec![]),
            _ => {}
        }
    }
}

/// Same mod id in two enabled jars.
fn duplicates(ctx: &mut Ctx) {
    let mods = ctx.mods.clone();
    for (id, list) in mods.iter() {
        let on: Vec<&ModFile> = list.iter().filter(|m| m.enabled).collect();
        if on.len() > 1 && !not_a_mod(id) {
            let acts = on.iter().map(|m| Action { kind: "disable".into(), arg: m.file.clone(), label: m.file.clone() }).collect();
            ctx.push("duplicate", "error", &[("mod", on[0].name.clone()), ("files", on.iter().map(|m| m.file.as_str()).collect::<Vec<_>>().join(", "))], acts);
        }
    }
}

fn summary_of(crash: &str) -> String {
    let mut out = vec![];
    let mut lines = crash.lines();
    while let Some(l) = lines.next() {
        if l.starts_with("Description:") {
            out.push(l.to_string());
            lines.next();
            out.extend(lines.by_ref().take(8).map(String::from));
            break;
        }
    }
    out.join("\n")
}

/// Analyses a profile after a game exit (or on demand). `since` = launch time (unix secs), 0 = newest files.
pub fn analyze(profile_dir: &Path, since: u64, exit_code: Option<i32>, ram_mb: u32, crash_file: Option<&Path>) -> Analysis {
    let fresh = |p: &Path| since == 0 || mtime(p) + 5 >= since;
    let mut files = vec![];

    let crash_path = match crash_file {
        Some(p) => Some(p.to_path_buf()),
        None => newest(&profile_dir.join("crash-reports"), |n| n.ends_with(".txt")).filter(|p| fresh(p)),
    };
    let crash = crash_path.as_deref().map(|p| read_tail(p, 2_000_000)).unwrap_or_default();
    if let Some(p) = &crash_path {
        files.push(file_ref("crash", p));
    }
    let log_path = profile_dir.join("logs").join("latest.log");
    let log = if log_path.exists() && (crash_file.is_none() && fresh(&log_path)) {
        files.push(file_ref("log", &log_path));
        read_tail(&log_path, 3_000_000)
    } else {
        String::new()
    };
    let hs_path = newest(profile_dir, |n| n.starts_with("hs_err_pid") && n.ends_with(".log")).filter(|p| crash_file.is_none() && fresh(p));
    let hs_err = hs_path.as_deref().map(|p| read_tail(p, 400_000)).unwrap_or_default();
    if let Some(p) = &hs_path {
        files.push(file_ref("hs_err", p));
    }

    let mods = mod_index(profile_dir);
    let mut ctx = Ctx { mods: &mods, problems: vec![], seen: Default::default() };
    let text = format!("{crash}\n{log}");
    rules(&text, &hs_err, exit_code, &mut ctx, ram_mb);
    duplicates(&mut ctx);

    let mut summary = summary_of(&crash);
    if summary.is_empty() {
        // No crash report: last error lines of the log.
        let errs: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("ERROR") || l.contains("Exception") || l.contains("Caused by"))
            .collect();
        summary = errs.iter().rev().take(8).rev().cloned().collect::<Vec<_>>().join("\n");
    }
    if summary.is_empty() && !hs_err.is_empty() {
        summary = hs_err.lines().take(12).collect::<Vec<_>>().join("\n");
    }
    let crashed = !crash.is_empty() || !hs_err.is_empty() || exit_code.map_or(false, |c| c != 0);
    // errors first
    ctx.problems.sort_by_key(|p| match p.severity.as_str() {
        "error" => 0,
        "warn" => 1,
        _ => 2,
    });
    Analysis { crashed, exit_code, files, summary, problems: ctx.problems }
}

/// All crash reports of a profile, newest first.
pub fn list_reports(profile_dir: &Path) -> Vec<FileRef> {
    let mut v: Vec<FileRef> = std::fs::read_dir(profile_dir.join("crash-reports"))
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().ends_with(".txt"))
                .map(|e| file_ref("crash", &e.path()))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    v
}

/// "Reset" a broken config: renamed to <name>.broken-<time> so the mod writes a fresh one.
pub fn reset_config(profile_dir: &Path, rel: &str) -> Result<String, String> {
    let rel = rel.replace('\\', "/");
    if !rel.starts_with("config/") || rel.contains("..") {
        return Err("not a config file".into());
    }
    let p = profile_dir.join(&rel);
    if !p.is_file() {
        return Err(format!("{rel} not found"));
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let name = format!("{}.broken-{stamp}", p.file_name().unwrap().to_string_lossy());
    std::fs::rename(&p, p.with_file_name(&name)).map_err(|e| e.to_string())?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Vec<Problem> {
        let mods = HashMap::new();
        let mut ctx = Ctx { mods: &mods, problems: vec![], seen: Default::default() };
        rules(text, "", Some(1), &mut ctx, 4096);
        ctx.problems
    }

    #[test]
    fn fabric_missing() {
        let p = run("- Mod 'Sodium Extra' (sodium-extra) 0.5.4 requires any version of sodium, which is missing!\n\
                     - Mod 'Mod Menu' (modmenu) 13.0.0 requires version 0.110.0 or later of 'Fabric API' (fabric-api), which is missing!");
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].params["dep"], "sodium");
        assert_eq!(p[1].params["dep"], "fabric-api");
        assert_eq!(p[1].actions[0].arg, "fabric-api");
    }

    #[test]
    fn forge_missing_and_java() {
        let p = run("Mod ID: 'geckolib', Requested by: 'mowziesmobs', Expected range: '[4.4,)', Actual version: '[MISSING]'\n\
            java.lang.UnsupportedClassVersionError: x has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0");
        assert!(p.iter().any(|x| x.id == "missing_dep" && x.params["dep"] == "geckolib"));
        assert!(p.iter().any(|x| x.id == "java_version" && x.params["need"] == "Java 21"));
    }

    #[test]
    fn oom_config_mixin() {
        let p = run("java.lang.OutOfMemoryError: Java heap space\n\
            com.google.gson.JsonSyntaxException: bad at config/sodium-options.json line 3\n\
            Mixin apply for mod lithium failed lithium.mixins.json:foo");
        assert!(p.iter().any(|x| x.id == "out_of_memory"));
        assert!(p.iter().any(|x| x.id == "bad_config" && x.params["file"] == "config/sodium-options.json"));
        assert!(p.iter().any(|x| x.id == "mixin" && x.params["mod"] == "lithium"));
    }

    #[test]
    fn wrong_mc() {
        let p = run("- Mod 'Xaero' (xaerominimap) 24.0 requires version 1.20.1 of 'Minecraft' (minecraft), but only the wrong version is present: 1.21.4!");
        assert_eq!(p[0].id, "wrong_mc");
        assert_eq!(p[0].params["need"], "version 1.20.1");
    }
}
