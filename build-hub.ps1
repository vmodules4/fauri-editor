# Builds the hub with its editors as executables in one folder: no Cargo is needed to run them.
#
#   pwsh editor/build-hub.ps1 [-Out dist/Hub] [-Projects <folder>, ...] [-Debug]
#
# In the folder: eng-hub.exe, eng-editor.exe (the editor on any project) and, for every project
# whose project.ron names an editor package, that package's executable as <package>.exe - the
# hub runs the one beside it. Projects default to every project.ron under games/. The hub still
# looks for projects in this repository (and in the ones added by hand). Also what the hub's
# session runs: the `eng` command (eng.exe, which Blender's Engine Export add-on finds here
# too), the converter (asset-import.exe) and the engine's Blender scripts (blender/); and that
# add-on packed (engine_export.zip, installed by blender/install.ps1 or Install from Disk).
param([string]$Out, [string[]]$Projects, [switch]$Debug)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if (-not $Out) { $Out = "$root\dist\Hub" }
$profile = if ($Debug) { 'debug' } else { 'release' }
$flags = @()
if (-not $Debug) { $flags += '--release' }
$target = "$root\target"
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
Build "$PSScriptRoot\Cargo.toml" 'eng-hub'
Build "$PSScriptRoot\Cargo.toml" 'eng-editor-app'
Place "$target\$profile\eng-hub.exe" "$Out\eng-hub.exe"
Place "$target\$profile\eng-editor.exe" "$Out\eng-editor.exe"
Build "$root\engine\Cargo.toml" 'eng-asset-import'
Place "$target\$profile\asset-import.exe" "$Out\asset-import.exe"
Build "$PSScriptRoot\Cargo.toml" 'eng-cli'
Place "$target\$profile\eng.exe" "$Out\eng.exe"
# The scripts the session runs Blender with (export_glb.py and the add-on's modules it imports).
Remove-Item "$Out\blender" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$Out\blender\engine_export" | Out-Null
Copy-Item "$PSScriptRoot\blender\*.py" "$Out\blender"
Copy-Item "$PSScriptRoot\blender\engine_export\*.py" "$Out\blender\engine_export"
& "$PSScriptRoot\blender\install.ps1" -Zip "$Out\engine_export.zip"

if (-not $Projects) {
    $Projects = Get-ChildItem "$root\games" -Recurse -Depth 2 -Filter project.ron | ForEach-Object { $_.DirectoryName }
}
foreach ($project in $Projects) {
    $text = Get-Content -Raw (Join-Path $project 'project.ron')
    if ($text -notmatch '(?m)^\s*editor:\s*Some\("([^"]+)"\)') { continue }
    $package = $Matches[1]
    # The package's workspace is the nearest Cargo.toml with [workspace] above the project file.
    $folder = (Resolve-Path $project).Path
    while ($folder -and -not ((Test-Path "$folder\Cargo.toml") -and (Select-String -Path "$folder\Cargo.toml" -Pattern '^\[workspace\]' -Quiet))) { $folder = Split-Path $folder -Parent }
    if (-not $folder) { throw "$project is in no Cargo workspace" }
    $manifest = "$folder\Cargo.toml"
    $meta = & cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json
    $binary = ($meta.packages | Where-Object name -eq $package).targets | Where-Object { $_.kind -contains 'bin' } | Select-Object -First 1
    if (-not $binary) { throw "$package has no executable" }
    Build $manifest $package
    Place "$target\$profile\$($binary.name).exe" "$Out\$package.exe"
}
Get-ChildItem $Out -Filter *.exe | Where-Object Name -notlike '*.old*.exe' | ForEach-Object { Write-Host ("{0,-28} {1,6:N0} MB" -f $_.Name, ($_.Length / 1MB)) }
Write-Host "HUB  $Out\eng-hub.exe"
