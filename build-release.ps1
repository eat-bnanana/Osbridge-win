param(
    [switch]$UseRsProxy,
    [string]$TargetDir = (Join-Path $PSScriptRoot 'src-tauri\target')
)

$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot 'src-tauri\Cargo.toml'
$cargo = if (Get-Command cargo -ErrorAction SilentlyContinue) { (Get-Command cargo).Source } else { Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
if (-not (Test-Path -LiteralPath $cargo)) { throw 'Rust stable is required. Install it with rustup from https://rustup.rs/.' }
$config = @()
if ($UseRsProxy) { $config = @('--config', (Join-Path $PSScriptRoot 'scripts\rsproxy.toml')) }
& $cargo @config build --release --locked --features custom-protocol --manifest-path $manifest --target-dir $TargetDir
if ($LASTEXITCODE -ne 0) { throw "Rust release build failed with exit code $LASTEXITCODE" }

$version = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version
$dist = Join-Path $PSScriptRoot 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$exe = Join-Path $dist 'Osbridge.exe'
Copy-Item -LiteralPath (Join-Path $TargetDir 'release\osbridge-windows.exe') -Destination $exe -Force
$zipName = "Osbridge-$version-Windows.zip"
$zip = Join-Path $dist $zipName
Compress-Archive -LiteralPath $exe -DestinationPath $zip -CompressionLevel Optimal -Force
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$zip.sha256" -Value "$hash  $zipName" -Encoding Ascii
Write-Host "Built $zip"
Write-Host "SHA256 $hash"
