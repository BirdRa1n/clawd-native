# Installs Clawd Native for this account, or takes it away with -Remove. What the owner set and
# recorded, in .clawd-native, stays. -Root and -Quiet are for tests.
param([switch]$Remove, [switch]$Quiet, [string]$Root = 'HKCU:\Software')
$ErrorActionPreference = 'Stop'

$name = 'Clawd Native'
$folder = Join-Path $env:LOCALAPPDATA "Programs\$name"
$program = Join-Path $folder 'clawd-native.exe'
$menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
$shortcut = Join-Path $menu "$name.lnk"
$entry = "$Root\Microsoft\Windows\CurrentVersion\Uninstall\$name"
$run = "$Root\Microsoft\Windows\CurrentVersion\Run"
$scheme = "$Root\Classes\clawd"

function Stop-Installed {
    # Only the copy in this folder.
    $running = Get-Process clawd-native -ErrorAction SilentlyContinue | Where-Object Path -eq $program
    if ($running) {
        $running | Stop-Process -Force
        $running | Wait-Process -Timeout 10
    }
}

function Remove-Files {
    # Only a folder that has our program.
    if (Test-Path $program) { Remove-Item $folder -Recurse -Force }
}

if ($Remove) {
    if (-not $Quiet) {
        "First use 'Disconnect from every tool' in Settings, About: only the program takes its hooks out."
        Read-Host 'Press Enter to remove the program, or close this window' | Out-Null
    }
    Stop-Installed
    if ((Get-ItemProperty $run -ErrorAction SilentlyContinue).$name -like "*$program*") {
        Remove-ItemProperty $run $name
    }
    $opens = Get-ItemProperty "$scheme\shell\open\command" -ErrorAction SilentlyContinue
    if ($opens.'(default)' -like "*$program*") { Remove-Item $scheme -Recurse }
    if (Test-Path $entry) { Remove-Item $entry -Recurse }
    if (Test-Path $shortcut) { Remove-Item $shortcut }
    # The console may be in it.
    Set-Location $env:TEMP
    Remove-Files
    if (-not $Quiet) {
        "$name was removed. Your settings are still in $env:USERPROFILE\.clawd-native."
    }
    return
}

$from = $PSScriptRoot
if (-not (Test-Path "$from\clawd-native.exe") -or -not (Test-Path "$from\resources\themes")) {
    throw 'Take everything out of the zip first, and then run Install.cmd.'
}
if ($from -ne $folder) {
    Stop-Installed
    Remove-Files
    New-Item -ItemType Directory -Force $folder | Out-Null
    Copy-Item "$from\*" $folder -Recurse
}

New-Item -ItemType Directory -Force $menu | Out-Null
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $program
$link.WorkingDirectory = $folder
$link.Save()

New-Item $entry -Force | Out-Null
$size = (Get-ChildItem $folder -Recurse -File | Measure-Object Length -Sum).Sum / 1KB
$uninstall = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$folder\setup.ps1`" -Remove"
@{
    DisplayName     = $name
    DisplayVersion  = (Get-Item $program).VersionInfo.ProductVersion
    DisplayIcon     = $program
    Publisher       = $name
    InstallLocation = $folder
    UninstallString = $uninstall
}.GetEnumerator() | ForEach-Object { Set-ItemProperty $entry $_.Key $_.Value }
Set-ItemProperty $entry EstimatedSize ([int]$size) -Type DWord
Set-ItemProperty $entry NoModify 1 -Type DWord
Set-ItemProperty $entry NoRepair 1 -Type DWord

if (-not $Quiet) {
    Start-Process $program
    "$name is installed and running. It is in the Start menu, too."
}
