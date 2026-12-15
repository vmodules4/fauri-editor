# Boundary check of the editor: it depends on the engine and on nothing of a game.
#
#   pwsh editor/tools/check-deps.ps1
#
# Fails (exit 1) when a package of the editor's workspace (editor/Cargo.toml) depends by path
# on anything outside editor/ that is not the engine's (a `fauri-*` package of another
# workspace: ../engine here, the engine's clone in a work folder). A game checks that the
# editor does not name it with `fauri check-names` (its `names` in project.ron).
$ErrorActionPreference = 'Stop'

$editor = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$manifest = Join-Path $editor 'Cargo.toml'
$problems = [System.Collections.Generic.List[string]]::new()

$json = & cargo metadata --format-version 1 --no-deps --manifest-path $manifest
if ($LASTEXITCODE) { Write-Host "cargo metadata failed for $manifest"; exit 1 }
$meta = $json | ConvertFrom-Json
foreach ($package in $meta.packages) {
    foreach ($dep in $package.dependencies) {
        if (-not $dep.path -or ([string]$dep.path).StartsWith("$editor$([IO.Path]::DirectorySeparatorChar)", 'OrdinalIgnoreCase') -or $dep.name -like 'fauri-*') { continue }
        $kind = if ($dep.kind) { $dep.kind } else { 'normal' }
        $problems.Add("dependency: $($package.name) -> $($dep.name) ($kind) at $($dep.path)")
    }
}

if ($problems.Count) {
    $problems | ForEach-Object { Write-Host $_ }
    Write-Host "check-deps: FAILED, $($problems.Count) problem(s) ($($meta.packages.Count) editor packages)"
    exit 1
}
Write-Host "check-deps: OK ($($meta.packages.Count) editor packages)"
exit 0
