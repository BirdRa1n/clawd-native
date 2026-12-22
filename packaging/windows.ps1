# Makes "dist\Clawd Native" and its zip. Nothing is published or installed.
#
#   powershell -ExecutionPolicy Bypass -File packaging\windows.ps1
#
# The zip has Install.cmd and Uninstall.cmd, which work for one account and need no
# administrator. The program is not signed.
# -Features is for trying updates (docs/releasing.md).
param([string]$Features = '')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.*)"').Groups[1].Value
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = 'target\dev' }
$more = if ($Features) { @('--features', $Features) } else { @() }
cargo build --release -p desktop @more
if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
$program = Join-Path $env:CARGO_TARGET_DIR 'release\clawd-native.exe'

$app = 'dist\Clawd Native'
if (Test-Path $app) { Remove-Item $app -Recurse -Force }
New-Item -ItemType Directory -Force "$app\resources" | Out-Null
Copy-Item $program $app
# Through a pipe: PowerShell does not wait for a program with windows.
$drawings = & $program drawings-folder | Out-String
Copy-Item $drawings.Trim() "$app\resources\themes" -Recurse
Copy-Item LICENSE, NOTICE.md "$app\resources"
Copy-Item packaging\windows\* $app

# The name that tools/sign-release.cjs and the installed apps look for.
$kind = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
$zip = "dist\Clawd-Native-$version-windows-$kind.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive $app $zip
$zip
