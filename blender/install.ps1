# Installs (or updates) the Engine Export add-on into a Blender 5.2+:
#
#   pwsh editor/blender/install.ps1 -Blender "C:\Program Files\Blender Foundation\Blender 5.2\blender.exe"
#   pwsh editor/blender/install.ps1 -Zip dist/Hub/engine_export.zip     # only pack it
#
# Packs engine_export/ into a zip and runs `blender --command extension install-file --enable`.
# Skein (bevyskein.dev) is installed the same way by hand: the add-on works with its components.
param([string]$Blender, [string]$Zip)
$ErrorActionPreference = 'Stop'
if (-not $Zip) { $Zip = Join-Path ([IO.Path]::GetTempPath()) 'engine_export.zip' }
New-Item -ItemType Directory -Force (Split-Path $Zip -Parent) | Out-Null
$files = Get-ChildItem "$PSScriptRoot\engine_export" -File | Where-Object Extension -ne '.pyc'
Compress-Archive -Path $files.FullName -DestinationPath $Zip -Force
Write-Host "packed $Zip"
if ($Blender) {
    & $Blender --background --command extension install-file -r user_default --enable $Zip
    if ($LASTEXITCODE) { throw "installing into $Blender failed" }
}
