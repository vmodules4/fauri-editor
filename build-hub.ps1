# Builds the hub with the editor as executables in one folder: no Cargo is needed to run them,
# and nothing in the folder is of a game.
#
#   pwsh editor/build-hub.ps1 [-Out editor/dist/Hub] [-Debug]
#
# In the folder: fauri-hub.exe and fauri-editor.exe (the one editor of every project). The hub
# lists the projects added by hand (and, with --root, the ones under that folder). Also what the hub's
# session runs: the `fauri` command (fauri.exe, which Blender's Engine Export add-on finds here
# too), the converter (asset-import.exe) and the engine's Blender scripts (blender/); and that
# add-on packed (engine_export.zip, installed by blender/install.ps1 or Install from Disk).
param([string]$Out, [switch]$Debug)
$ErrorActionPreference = 'Stop'
if (-not $Out) { $Out = "$PSScriptRoot\dist\Hub" }
$profile = if ($Debug) { 'debug' } else { 'release' }
$flags = @()
if (-not $Debug) { $flags += '--release' }
# The workspace's target folder (a work folder's .cargo/config.toml may name a shared one).
$target = (& cargo metadata --format-version 1 --no-deps --manifest-path "$PSScriptRoot\Cargo.toml" | ConvertFrom-Json).target_directory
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
        $name = [IO.Path]::ChangeExtension($to, "old$number.exe")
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
Build "$PSScriptRoot\Cargo.toml" 'fauri-hub'
Build "$PSScriptRoot\Cargo.toml" 'fauri-editor-app'
Place "$target\$profile\fauri-hub.exe" "$Out\fauri-hub.exe"
Place "$target\$profile\fauri-editor.exe" "$Out\fauri-editor.exe"
Build "$PSScriptRoot\Cargo.toml" 'fauri-asset-import'
Place "$target\$profile\asset-import.exe" "$Out\asset-import.exe"
Build "$PSScriptRoot\Cargo.toml" 'fauri-cli'
Place "$target\$profile\fauri.exe" "$Out\fauri.exe"
# The scripts the session runs Blender with (export_glb.py and the add-on's modules it imports).
Remove-Item "$Out\blender" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$Out\blender\engine_export" | Out-Null
Copy-Item "$PSScriptRoot\blender\*.py" "$Out\blender"
Copy-Item "$PSScriptRoot\blender\engine_export\*.py" "$Out\blender\engine_export"
& "$PSScriptRoot\blender\install.ps1" -Zip "$Out\engine_export.zip"

Get-ChildItem $Out -Filter *.exe | Where-Object Name -notlike '*.old*.exe' | ForEach-Object { Write-Host ("{0,-28} {1,6:N0} MB" -f $_.Name, ($_.Length / 1MB)) }
Write-Host "HUB  $Out\fauri-hub.exe"
