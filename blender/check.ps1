# Blender check: what is in git is what the game's code and its .blend files make.
#
#   pwsh editor/blender/check.ps1 -Game <game folder> [-Editor <the game's editor exe>]
#       [-Blender <blender exe>] [-Converter <asset-import exe>] [-Assets assets]
#
# 1. registry.json: the game's editor writes the types again (`--registry`); the file in git
#    must already be that. Skipped without -Editor.
# 2. Every .blend of the import list's `blender` section is exported without the window; a
#    component whose type or field the game no longer has stops here.
# 3. The converter runs on all of them; the assets in git must already be the result (a .blend
#    committed without its converted files, or a converter change not run over the files).
#
# The assets folder must have no uncommitted changes when it starts. What the
# check changes stays in the working tree: commit it, or `git checkout` it. Exit 1 on a problem.
param(
    [Parameter(Mandatory)][string]$Game,
    [string]$Editor,
    [string]$Blender,
    [string]$Converter,
    [string]$Assets = 'assets'
)
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$game = (Resolve-Path $Game).Path
$list = Join-Path $game 'import.ron'
$assetDir = Join-Path $game $Assets
$problems = [System.Collections.Generic.List[string]]::new()

function Find-Tool([string]$given, [string]$variable, [string[]]$places, [string]$what) {
    $candidates = @($given, [Environment]::GetEnvironmentVariable($variable)) + $places
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path $candidate)) { return (Resolve-Path $candidate).Path }
    }
    $onPath = Get-Command ([IO.Path]::GetFileNameWithoutExtension($places[-1])) -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    Write-Host "$what not found: pass it, or set $variable."
    exit 2
}

function Get-Changed([string[]]$paths) {
    # By content: files that differ from the index, and new ones.
    @(& git -C $game diff --name-only -- @paths 2>$null) + @(& git -C $game ls-files --others --exclude-standard -- @paths)
}

$blender = Find-Tool $Blender 'BLENDER' @('blender.exe') 'Blender (-Blender)'
$converter = Find-Tool $Converter 'ENG_ASSET_IMPORT' @(
    (Join-Path $root 'target\debug\asset-import.exe'), (Join-Path $root 'target\release\asset-import.exe'), 'asset-import.exe'
) 'The converter (-Converter)'

$dirty = Get-Changed @($Assets)
if ($dirty) {
    Write-Host "Uncommitted changes in the way (commit or stash them first):"
    $dirty | Select-Object -First 10 | ForEach-Object { Write-Host "  $_" }
    exit 2
}

# --- 1. the types ------------------------------------------------------------------------
$registry = Join-Path $game 'registry.json'
function Get-Types { if (Test-Path $registry) { (Get-FileHash $registry).Hash } else { '' } }
if ($Editor) {
    $before = Get-Types
    $run = Start-Process -FilePath (Resolve-Path $Editor).Path -ArgumentList @('--project', "`"$game`"", '--registry', '--background', '--mute') -Wait -PassThru -WindowStyle Hidden
    if ($run.ExitCode) { $problems.Add("the editor's --registry run failed (exit $($run.ExitCode))") }
    if ((Get-Types) -ne $before) { $problems.Add("registry.json was behind the game's code: commit the one just written") }
    elseif (Get-Changed @('registry.json')) { $problems.Add("registry.json is not committed") }
} else {
    Write-Host "registry.json is not checked against the code (no -Editor)."
}

# --- 2. the exports ----------------------------------------------------------------------
$jobs = @(& $converter --blender $list $assetDir --list)
if ($LASTEXITCODE) { Write-Host "The converter cannot list $list"; exit 1 }
$script = Join-Path $PSScriptRoot 'export_glb.py'
$exported = 0
foreach ($job in $jobs) {
    $source = ($job -split "`t")[0]
    $glb = Join-Path $game $source
    # art/export/<name>.glb is the export of art/<name>.blend.
    $blend = Join-Path (Split-Path (Split-Path $glb)) ([IO.Path]::GetFileNameWithoutExtension($glb) + '.blend')
    if (-not (Test-Path $blend)) { $problems.Add("${source}: no $blend"); continue }
    $output = & $blender --background --python-exit-code 1 $blend --python $script -- $glb 2>&1
    if ($LASTEXITCODE -or -not ($output -match '^EXPORTED ')) {
        $why = @($output | Where-Object { $_ -and $_ -notmatch '^(Blender |Read |Traceback|  File |    |INFO|\d\d:\d\d)' }) | Select-Object -Last 12
        $problems.Add("$(Split-Path $blend -Leaf): the export failed`n    " + ($why -join "`n    "))
        continue
    }
    $exported++
}

# --- 3. the converted files --------------------------------------------------------------
if (-not $problems) {
    $output = & $converter --blender $list $assetDir 2>&1
    if ($LASTEXITCODE) {
        $problems.Add("the converter failed`n    " + (($output | Select-Object -Last 8) -join "`n    "))
    } else {
        $changed = Get-Changed @($Assets)
        if ($changed) {
            $shown = ($changed | Select-Object -First 15) -join "`n    "
            $more = if ($changed.Count -gt 15) { "`n    ... and $($changed.Count - 15) more" } else { '' }
            $problems.Add("$($changed.Count) converted files differ from git (commit them with their .blend):`n    $shown$more")
        }
    }
}

if ($problems) {
    Write-Host "Blender check FAILED:"
    $problems | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "Blender check OK: $exported .blend files give the assets in git."
