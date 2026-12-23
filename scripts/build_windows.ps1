# Builds Data Hub for Windows and puts it in dist\DataHub with everything it runs beside it.
#   powershell -ExecutionPolicy Bypass -File scripts\build_windows.ps1            builds and packs
#   powershell -ExecutionPolicy Bypass -File scripts\build_windows.ps1 -Install   also copies it to your programs
#                                                                                 and adds it to the Start menu
# Matches, settings and portraits live in %APPDATA%\Data Hub and are never touched here.
param([switch]$NoBuild, [switch]$Install)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $NoBuild) {
    # cargo writes its progress to stderr: only the exit code decides
    $ErrorActionPreference = "Continue"
    & cargo build --release --locked -p hub-app --bin datahub -p hub-core --bin matchhub
    if ($LASTEXITCODE -ne 0) { Write-Output "the build failed"; exit 1 }
    $ErrorActionPreference = "Stop"
}

$out = Join-Path $root "dist\DataHub"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force -Path (Join-Path $out "scripts\data") | Out-Null
Copy-Item "target\release\datahub.exe", "target\release\matchhub.exe" $out
# the scripts "Fetch on this PC" runs
foreach ($f in "ingest_leagues.py", "leagues.json", "windows_ingest_setup.ps1", "scrape_whoscored.py", "fetch_crests.py") {
    Copy-Item (Join-Path "scripts" $f) (Join-Path $out "scripts")
}
foreach ($f in "entity_clubs.tsv.gz", "club_aliases.tsv") {
    Copy-Item (Join-Path "scripts\data" $f) (Join-Path $out "scripts\data")
}
# the recap video project, without the packages npm installs on first use
Get-ChildItem "video" -Exclude "node_modules", "out", "examples" | Copy-Item -Destination (New-Item -ItemType Directory -Force -Path (Join-Path $out "video")).FullName -Recurse
Write-Output "packed $out"

if ($Install) {
    $app = Join-Path $env:LOCALAPPDATA "Programs\Data Hub"
    if (Get-Process datahub -ErrorAction SilentlyContinue) { Write-Output "Data Hub is open: close it and run this again"; exit 1 }
    New-Item -ItemType Directory -Force -Path $app | Out-Null
    Copy-Item (Join-Path $out "*") $app -Recurse -Force
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath("Programs")) "Data Hub.lnk"))
    $link.TargetPath = Join-Path $app "datahub.exe"
    $link.WorkingDirectory = $app
    $link.Save()
    Write-Output "installed: Data Hub is in the Start menu"
}
