# Builds a signed release and uploads it to GitHub Releases.
#   .\release.ps1            -> DRAFT release (hidden; auto-update ignores drafts)
#   .\release.ps1 -Publish   -> public release (auto-update picks it up)
# Needs .secrets\viento-updater.key and .secrets\updater-key-password.txt (never commit them; back them up!).
param([switch]$Publish, [string]$Notes = "")

$root = $PSScriptRoot
. (Join-Path $root 'env.ps1')
$conf = Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json
$version = $conf.version
$tag = "v$version"

$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content (Join-Path $root '.secrets\viento-updater.key') -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content (Join-Path $root '.secrets\updater-key-password.txt') -Raw).Trim()

Push-Location $root
$ErrorActionPreference = 'Continue'
npm run tauri build
$code = $LASTEXITCODE
Pop-Location
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
if ($code -ne 0) { throw "tauri build failed ($code)" }

$nsis = Join-Path $root 'src-tauri\target\release\bundle\nsis'
$setup = Get-ChildItem $nsis -Filter "*_${version}_x64-setup.exe" | Select-Object -First 1
$sig = Get-Item "$($setup.FullName).sig"
# GitHub replaces spaces in asset names with dots.
$assetName = $setup.Name -replace ' ', '.'
$latest = [ordered]@{
    version   = $version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = (Get-Content $sig.FullName -Raw).Trim()
            url       = "https://github.com/oguzemrehank-rgb/viento-client/releases/download/$tag/$assetName"
        }
    }
}
$latestPath = Join-Path $nsis 'latest.json'
[IO.File]::WriteAllText($latestPath, ($latest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))

$args = @('release', 'create', $tag, $setup.FullName, $sig.FullName, $latestPath, '--title', "Viento Client $version", '--notes', ($(if ($Notes) { $Notes } else { "Viento Client $version" })))
if (-not $Publish) { $args += '--draft' }
gh @args
Write-Host "Release $tag created $(if ($Publish) { '(public)' } else { '(DRAFT - hidden)' })"
