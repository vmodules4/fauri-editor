# Builds the hub with the editor as executables in one folder: no Cargo is needed to run them,
# and nothing in the folder is of a game.
#
#   pwsh editor/build-hub.ps1 [-Out editor/dist/Hub] [-Debug] [-Together]
#
# -Together builds the four programs in one Cargo run: what they share is compiled once (a
# clean machine, CI). Without it each is built alone, as the editor's own Rebuild (F5) does, so
# the two share what is built.
#
# Works on Windows, Linux and macOS (PowerShell 7); the executables have no .exe elsewhere.
#
# In the folder: fauri-hub.exe and fauri-editor.exe (the one editor of every project). The hub
# lists the projects added by hand (and, with --root, the ones under that folder). Also what the hub's
# session runs: the `fauri` command (fauri.exe, which Blender's Fauri Export add-on finds here
# too), the converter (asset-import.exe) and the engine's Blender scripts (blender/); and that
# add-on packed (engine_export.zip, installed by blender/install.ps1 or Install from Disk);
# LICENSE.txt and THIRD-PARTY.txt (the packages it is built from, with their licences).
param([string]$Out, [switch]$Debug, [switch]$Together)
$ErrorActionPreference = 'Stop'
if (-not $Out) { $Out = "$PSScriptRoot/dist/Hub" }
# Windows PowerShell 5 has no $IsWindows and runs on Windows only.
$exe = if ($PSVersionTable.PSVersion.Major -lt 6 -or $IsWindows) { '.exe' } else { '' }
$profile = if ($Debug) { 'debug' } else { 'release' }
$flags = @()
if (-not $Debug) { $flags += '--release' }
# The workspace's target folder (a work folder's .cargo/config.toml may name a shared one).
$target = (& cargo metadata --format-version 1 --no-deps --manifest-path "$PSScriptRoot/Cargo.toml" | ConvertFrom-Json).target_directory
# An editor is built often: no whole-program pass (a game's release profile may have one). The
# same settings as the editor's own Rebuild (F5), so the two share what is built.
$env:CARGO_PROFILE_RELEASE_LTO = 'off'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'

function Build($manifest, $package) {
    & cargo build @flags --manifest-path $manifest --target-dir $target -p $package
    if ($LASTEXITCODE) { throw "building $package failed" }
}

# A running executable cannot be written over, but it can be renamed: one that is in use is
# moved aside (<name>.old.exe, removed by the next build) and keeps running until it is closed.
function Place($from, $to) {
    # The first aside name no running executable holds: <name>.old.exe, <name>.old1.exe, ...
    $old = $null
    foreach ($number in '', 1, 2, 3, 4, 5, 6, 7) {
        $name = if ($exe) { [IO.Path]::ChangeExtension($to, "old$number.exe") } else { "$to.old$number" }
        Remove-Item $name -Force -ErrorAction SilentlyContinue
        if (-not $old -and -not (Test-Path $name)) { $old = $name }
    }
    try { Copy-Item $from $to -Force }
    catch {
        Move-Item $to $old -Force
        Copy-Item $from $to -Force
        Write-Host "$(Split-Path $to -Leaf) is running: the new one starts with its next launch"
    }
}

New-Item -ItemType Directory -Force $Out | Out-Null
$manifest = "$PSScriptRoot/Cargo.toml"
# (package, the executable it builds)
$programs = @(('fauri-hub', 'fauri-hub'), ('fauri-editor-app', 'fauri-editor'), ('fauri-asset-import', 'asset-import'), ('fauri-cli', 'fauri'))
if ($Together) {
    $packages = $programs | ForEach-Object { '-p'; $_[0] }
    & cargo build @flags --manifest-path $manifest --target-dir $target @packages
    if ($LASTEXITCODE) { throw 'building the hub failed' }
}
foreach ($one in $programs) {
    if (-not $Together) { Build $manifest $one[0] }
    Place "$target/$profile/$($one[1])$exe" "$Out/$($one[1])$exe"
}
# The scripts the session runs Blender with (export_glb.py and the add-on's modules it imports).
Remove-Item "$Out/blender" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$Out/blender/engine_export" | Out-Null
Copy-Item "$PSScriptRoot/blender/*.py" "$Out/blender"
Copy-Item "$PSScriptRoot/blender/engine_export/*.py" "$Out/blender/engine_export"
& "$PSScriptRoot/blender/install.ps1" -Zip "$Out/engine_export.zip"

# The licences: this code's, and the list of what it is built from (every package Cargo
# resolves, for any system).
Copy-Item "$PSScriptRoot/LICENSE" "$Out/LICENSE.txt"
$packages = (& cargo metadata --format-version 1 --manifest-path $manifest | ConvertFrom-Json).packages | Where-Object { $_.source }
$lines = $packages | Sort-Object name, version | ForEach-Object { "{0} {1}  {2}  {3}" -f $_.name, $_.version, $_.license, $_.repository }
Set-Content "$Out/THIRD-PARTY.txt" (@('Fauri Hub is built from these packages (name, version, licence, source):', '') + $lines)

Get-ChildItem $Out -File | Where-Object { $_.Name -notlike '*.old*' -and ($_.Extension -eq '.exe' -or -not $_.Extension) } | ForEach-Object { Write-Host ("{0,-28} {1,6:N0} MB" -f $_.Name, ($_.Length / 1MB)) }
Write-Host "HUB  $Out/fauri-hub$exe"
