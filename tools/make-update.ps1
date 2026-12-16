# Cuts a built hub's folder into the pieces the hub updates itself by (fauri_session::update):
# each program alone and the files beside them, one zip each, with the list of them
# (update-<system>.json: per piece its archive, the archive's SHA-256 and size, a hash of what
# is in it, its files). The list is also written into the folder as update.json: what that
# hub was made from.
#
#   pwsh tools/make-update.ps1 -Folder dist/FauriHub -System windows-x64 -Version v0.3.6 -Out update
param([Parameter(Mandatory)][string]$Folder, [Parameter(Mandatory)][string]$System, [Parameter(Mandatory)][string]$Version, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$Folder = (Resolve-Path $Folder).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

function Hash($file) { (Get-FileHash $file -Algorithm SHA256).Hash.ToLower() }
function Relative($file) { $file.Substring($Folder.Length + 1).Replace('\', '/') }
# One hash of a set of files: of their names and hashes, in order.
function Content($files) {
    $lines = $files | Sort-Object | ForEach-Object { "$(Relative $_):$(Hash $_)" }
    $bytes = [Text.Encoding]::UTF8.GetBytes(($lines -join "`n"))
    ([BitConverter]::ToString([Security.Cryptography.SHA256]::HashData($bytes)) -replace '-', '').ToLower()
}

$all = Get-ChildItem $Folder -Recurse -File | Where-Object { $_.Name -ne 'update.json' -and $_.Name -notlike '*.old*' } | ForEach-Object FullName
$programs = [ordered]@{ hub = 'fauri-hub'; editor = 'fauri-editor'; fauri = 'fauri'; converter = 'asset-import' }
$taken = @()
$pieces = @()
foreach ($name in @($programs.Keys) + 'files') {
    if ($name -eq 'files') { $files = @($all | Where-Object { $taken -notcontains $_ }) }
    else { $files = @($all | Where-Object { (Split-Path $_ -Parent) -eq $Folder -and [IO.Path]::GetFileNameWithoutExtension($_) -eq $programs[$name] -and ([IO.Path]::GetExtension($_) -in '', '.exe') }) }
    if (-not $files) { throw "the piece $name has no files in $Folder" }
    $taken += $files
    # The piece's files as they lie in the folder, zipped.
    $stage = Join-Path $Out "stage-$name"
    Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
    foreach ($file in $files) {
        $to = Join-Path $stage (Relative $file)
        New-Item -ItemType Directory -Force (Split-Path $to -Parent) | Out-Null
        Copy-Item $file $to
    }
    $asset = "FauriHub-$System-$name.zip"
    $zip = Join-Path $Out $asset
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    Compress-Archive -Path "$stage/*" -DestinationPath $zip
    Remove-Item $stage -Recurse -Force
    $pieces += [ordered]@{ name = $name; asset = $asset; sha256 = Hash $zip; size = (Get-Item $zip).Length; content = Content $files; files = [string[]]@($files | ForEach-Object { Relative $_ } | Sort-Object) }
}
$json = [ordered]@{ version = $Version; pieces = $pieces } | ConvertTo-Json -Depth 5
# No byte order mark: the hub reads plain JSON.
$plain = [Text.UTF8Encoding]::new($false)
[IO.File]::WriteAllText((Join-Path $Out "update-$System.json"), $json, $plain)
[IO.File]::WriteAllText((Join-Path $Folder 'update.json'), $json, $plain)
$pieces | ForEach-Object { Write-Host ("{0,-10} {1,6:N1} MB  {2} file(s)" -f $_.name, ($_.size / 1MB), $_.files.Count) }
