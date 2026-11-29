# Dot-source this before building:  . .\env.ps1
# Keeps every toolchain, cache and temp dir on E: (ASCII paths only).
$root = $PSScriptRoot
$tc   = Join-Path $root '.toolchain'
$env:RUSTUP_HOME      = Join-Path $tc 'rustup'
$env:CARGO_HOME       = Join-Path $tc 'cargo'
$env:npm_config_cache = Join-Path $root '.npm-cache'
$env:TMP              = Join-Path $root '.tmp'
$env:TEMP             = $env:TMP
New-Item -ItemType Directory -Force $env:TMP, $env:npm_config_cache | Out-Null
$cargoBin = Join-Path $env:CARGO_HOME 'bin'
if (($env:PATH -split ';') -notcontains $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
