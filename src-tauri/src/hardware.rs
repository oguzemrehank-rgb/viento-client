// Smart optimization (Stage 9): reads this PC's hardware locally (never sent anywhere), puts it
// into categories (weak GPU / weak CPU / low RAM / high ping / strong) and turns that into a plan:
// which optimization mods to add, which video options to lower and how much RAM to give the game.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Hardware {
    pub cpu: String,
    pub cores: u32,
    pub threads: u32,
    pub ram_mb: u64,
    pub gpu: String,
    pub vram_mb: Option<u64>,
    pub gpu_integrated: bool,
    /// Average TCP connect time to Mojang (ms), only when the player allowed the network check.
    pub ping_ms: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Categories {
    pub weak_gpu: bool,
    pub weak_cpu: bool,
    pub low_ram: bool,
    pub slow_net: bool,
    pub strong: bool,
}

// ------------------------------------------------------------ detection (Windows)

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawGpu {
    name: String,
    vram: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct Raw {
    cpu: String,
    cores: u32,
    threads: u32,
    ram: f64,
    gpus: Vec<RawGpu>,
}

/// Reads CPU, RAM and GPU with PowerShell/CIM (no window, nothing leaves the PC).
pub fn detect() -> Hardware {
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$c = Get-CimInstance Win32_Processor | Select-Object -First 1
$cs = Get-CimInstance Win32_ComputerSystem
$vram = @{}
Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' |
  Where-Object { $_.PSChildName -match '^\d{4}$' } | ForEach-Object {
    $p = Get-ItemProperty $_.PSPath
    $q = $p.'HardwareInformation.qwMemorySize'
    if ($p.DriverDesc -and $q) { $vram[$p.DriverDesc] = [double]$q }
  }
$g = @(Get-CimInstance Win32_VideoController | ForEach-Object {
  $v = $vram[$_.Name]; if (-not $v) { $v = [double]$_.AdapterRAM }
  [pscustomobject]@{ Name = $_.Name; Vram = $v }
})
[pscustomobject]@{
  Cpu = $c.Name; Cores = [int]$c.NumberOfCores; Threads = [int]$c.NumberOfLogicalProcessors
  Ram = [double]$cs.TotalPhysicalMemory; Gpus = $g
} | ConvertTo-Json -Depth 3 -Compress
"#;
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SCRIPT]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let raw: Raw = cmd
        .output()
        .ok()
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or_default();

    // Pick the strongest GPU (dedicated with the most memory first).
    let best = raw
        .gpus
        .iter()
        .filter(|g| !g.name.is_empty() && !g.name.to_lowercase().contains("basic display"))
        .max_by_key(|g| ((!is_integrated(&g.name)) as u64, g.vram.unwrap_or(0.0) as u64));
    let gpu = best.map(|g| g.name.trim().to_string()).unwrap_or_default();
    let vram_mb = best.and_then(|g| g.vram).filter(|v| *v > 0.0).map(|v| (v / 1_048_576.0) as u64);
    Hardware {
        cpu: raw.cpu.trim().to_string(),
        cores: raw.cores,
        threads: raw.threads,
        ram_mb: (raw.ram / 1_048_576.0) as u64,
        gpu_integrated: is_integrated(&gpu) || vram_mb.is_some_and(|v| v < 1024),
        gpu,
        vram_mb,
        ping_ms: None,
    }
}

fn is_integrated(name: &str) -> bool {
    let n = name.to_lowercase();
    (n.contains("intel") && (n.contains("uhd") || n.contains("hd graphics") || n.contains("iris") || n.contains("graphics")) && !n.contains("arc"))
        || n == "amd radeon(tm) graphics"
        || n.contains("radeon(tm) vega")
        || n.contains("vega 8")
        || n.contains("vega 6")
        || n.contains("radeon graphics")
}

/// Average TCP connect time to Mojang's session server (3 tries). Sends no data.
pub async fn ping() -> Option<u32> {
    let mut total = 0u128;
    let mut ok = 0u128;
    for _ in 0..3 {
        let t = Instant::now();
        let r = tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect("sessionserver.mojang.com:443")).await;
        if let Ok(Ok(_)) = r {
            total += t.elapsed().as_millis();
            ok += 1;
        }
    }
    (ok > 0).then(|| (total / ok) as u32)
}

// ------------------------------------------------------------ classification

fn weak_cpu_name(cpu: &str) -> bool {
    let c = cpu.to_lowercase();
    ["celeron", "pentium", "atom", "athlon", "a4-", "a6-", "a8-", "a9-", "a10-", "e1-", "e2-"].iter().any(|k| c.contains(k))
        || regex_like_old_i3(&c)
}

/// Core i3 up to 7th gen and other very old Core CPUs.
fn regex_like_old_i3(c: &str) -> bool {
    if let Some(pos) = c.find("i3-") {
        let generation = c[pos + 3..].chars().next().and_then(|d| d.to_digit(10)).unwrap_or(9);
        return generation <= 7;
    }
    c.contains("core(tm)2") || c.contains("core 2")
}

pub fn classify(h: &Hardware) -> Categories {
    let low_ram = h.ram_mb > 0 && h.ram_mb < 7_500;
    let weak_cpu = (h.threads > 0 && h.threads <= 4) || weak_cpu_name(&h.cpu);
    let weak_gpu = h.gpu.is_empty() || h.gpu_integrated || h.vram_mb.is_some_and(|v| v < 2_048);
    let slow_net = h.ping_ms.is_some_and(|p| p > 120);
    let strong = !low_ram && !weak_cpu && !weak_gpu && h.ram_mb >= 15_000 && h.threads >= 8 && h.vram_mb.unwrap_or(0) >= 5_500;
    Categories { weak_gpu, weak_cpu, low_ram, slow_net, strong }
}

/// RAM to give the game (MB), leaving enough for Windows.
pub fn recommended_ram(total_mb: u64) -> u32 {
    match total_mb {
        0 => 4096,
        t if t <= 4_500 => 1536,
        t if t <= 6_500 => 2048,
        t if t <= 9_000 => 3072,
        t if t <= 13_000 => 4096,
        t if t <= 17_000 => 5120,
        _ => 6144,
    }
}

// ------------------------------------------------------------ plan

/// Always installed (Fabric/Quilt/NeoForge, where a build exists).
pub const CORE: &[&str] = &["sodium", "lithium", "ferrite-core", "immediatelyfast", "entityculling", "modernfix", "dynamic-fps"];
pub const WEAK_GPU: &[&str] = &["moreculling", "badoptimizations"];
pub const WEAK_CPU: &[&str] = &["c2me-fabric", "scalablelux", "noisium", "vmp-fabric", "clumps"];
pub const LOW_RAM: &[&str] = &["memoryleakfix"];
pub const SLOW_NET: &[&str] = &["krypton"];
pub const STRONG: &[&str] = &["iris", "sodium-extra"];

pub fn plan_mods(c: &Categories) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = CORE.to_vec();
    if c.weak_gpu {
        v.extend_from_slice(WEAK_GPU);
    }
    if c.weak_cpu {
        v.extend_from_slice(WEAK_CPU);
    }
    if c.low_ram {
        v.extend_from_slice(LOW_RAM);
    }
    if c.slow_net {
        v.extend_from_slice(SLOW_NET);
    }
    if c.strong {
        v.extend_from_slice(STRONG);
    }
    v
}

/// Video options for the weak areas (light mode adds the full light list on top).
pub fn plan_options(c: &Categories) -> Vec<(&'static str, &'static str)> {
    let mut v = vec![];
    if c.weak_gpu {
        v.extend_from_slice(&[
            ("graphicsMode", "0"),
            ("renderClouds", "\"false\""),
            ("particles", "1"),
            ("entityShadows", "false"),
            ("biomeBlendRadius", "0"),
            ("mipmapLevels", "0"),
        ]);
    }
    if c.weak_cpu {
        v.push(("simulationDistance", "6"));
    }
    if c.weak_gpu || c.weak_cpu || c.low_ram {
        v.push(("renderDistance", if c.low_ram && c.weak_gpu { "8" } else { "10" }));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(cpu: &str, threads: u32, ram: u64, gpu: &str, vram: Option<u64>) -> Hardware {
        Hardware { cpu: cpu.into(), cores: threads / 2, threads, ram_mb: ram, gpu: gpu.into(), vram_mb: vram, gpu_integrated: is_integrated(gpu) || vram.is_some_and(|v| v < 1024), ping_ms: None }
    }

    #[test]
    fn categories() {
        let laptop = classify(&hw("Intel(R) Core(TM) i3-7100U CPU @ 2.40GHz", 4, 4_000, "Intel(R) HD Graphics 620", Some(128)));
        assert!(laptop.weak_gpu && laptop.weak_cpu && laptop.low_ram && !laptop.strong);
        let gamer = classify(&hw("AMD Ryzen 7 5800X 8-Core Processor", 16, 32_000, "NVIDIA GeForce RTX 3070", Some(8_192)));
        assert_eq!(gamer, Categories { strong: true, ..Default::default() });
        let mid = classify(&hw("Intel(R) Core(TM) i5-10400F", 12, 16_000, "NVIDIA GeForce GTX 1050 Ti", Some(4_096)));
        assert!(!mid.weak_gpu && !mid.weak_cpu && !mid.low_ram && !mid.strong);
        assert!(plan_mods(&laptop).contains(&"c2me-fabric") && plan_mods(&laptop).contains(&"moreculling"));
        assert_eq!(recommended_ram(4_000), 1536);
        assert_eq!(recommended_ram(16_300), 5120);
    }
}
