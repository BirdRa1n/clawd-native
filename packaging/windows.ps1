# Makes "dist\Clawd Native", its zip and the installer. Nothing is published or installed.
#
#   powershell -ExecutionPolicy Bypass -File packaging\windows.ps1
#
# The installer is what people download, and has the zip in it. The zip is what installed apps
# update from. Neither program is signed.
# -Features is for trying updates (docs/releasing.md).
param([string]$Features = '')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.*)"').Groups[1].Value
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = 'target\dev' }
# Its own folder: these flags are not those of the other builds.
$env:CARGO_TARGET_DIR = Join-Path $env:CARGO_TARGET_DIR 'package'
# The C runtime goes in the programs. A new Windows does not have it, and they would not open.
$env:RUSTFLAGS = '-C target-feature=+crt-static'
$more = if ($Features) { @('--features', $Features) } else { @() }

function Build($what) {
    cargo build --locked --release -p $what @more
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
}

Build desktop
$program = Join-Path $env:CARGO_TARGET_DIR 'release\clawd-native.exe'

$app = 'dist\Clawd Native'
if (Test-Path $app) { Remove-Item $app -Recurse -Force }
New-Item -ItemType Directory -Force "$app\resources" | Out-Null
Copy-Item $program $app
# Through a pipe: PowerShell does not wait for a program with windows.
$drawings = & $program drawings-folder | Out-String
Copy-Item $drawings.Trim() "$app\resources\themes" -Recurse
Copy-Item LICENSE, NOTICE.md "$app\resources"
# The pet of the first run, which the installer shows too. Its art is not in this repository
# (docs/06-licensing-and-art.md): it is downloaded and checked against the hash of the catalogue
# that comes with the app.
& $program bundle-pet "$app\resources\bundled" | Out-String | Out-Null
if (-not (Test-Path "$app\resources\bundled\clawd-alive\theme.json")) { throw 'Clawd Alive did not come.' }

# The name that tools/sign-release.cjs and the installed apps look for.
$kind = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
$zip = "dist\Clawd-Native-$version-windows-$kind.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive $app $zip

$env:CLAWD_PACKAGE = (Resolve-Path $zip).Path
Build setup
$setup = "dist\Clawd-Native-$version-windows-$kind-setup.exe"
Copy-Item (Join-Path $env:CARGO_TARGET_DIR 'release\clawd-native-setup.exe') $setup -Force
$zip
$setup
