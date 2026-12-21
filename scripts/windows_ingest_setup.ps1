# One-time setup for "Fetch on this PC" (Data Hub > Settings > League data), the Windows twin of mac_ingest_setup.sh.
# Creates a Python environment inside the app's data folder and fetches the pinned scraper. It uses the Google
# Chrome that is already installed (Playwright channel "chrome"), so no browser is downloaded.
param([string]$Base = "$env:APPDATA\Data Hub")
$ErrorActionPreference = "Stop"

function Invoke-Step([string]$Exe, [string[]]$Arguments) {
    # native tools write progress to stderr: only the exit code decides
    $ErrorActionPreference = "Continue"
    & $Exe @Arguments
    if ($LASTEXITCODE -ne 0) { [Console]::Error.WriteLine("$Exe failed (exit $LASTEXITCODE)"); exit 1 }
}

if (-not (Get-Command git -ErrorAction SilentlyContinue)) { [Console]::Error.WriteLine("git not found: winget install Git.Git"); exit 1 }
New-Item -ItemType Directory -Force -Path $Base | Out-Null
$venv = Join-Path $Base "ingest-venv"
$python = Join-Path $venv "Scripts\python.exe"
if (-not (Test-Path $python)) {
    if (Get-Command py -ErrorAction SilentlyContinue) { Invoke-Step "py" @("-3", "-m", "venv", $venv) }
    elseif (Get-Command python -ErrorAction SilentlyContinue) { Invoke-Step "python" @("-m", "venv", $venv) }
    else { [Console]::Error.WriteLine("Python not found: winget install Python.Python.3.12"); exit 1 }
}
# no quotes and no > inside the arguments: Windows PowerShell does not pass them on reliably
Invoke-Step $python @("-m", "pip", "install", "--quiet", "pandas~=2.3", "playwright~=1.40")
$fat = Join-Path $Base "fat"
if (-not (Test-Path $fat)) {
    Invoke-Step "git" @("clone", "--filter=blob:none", "--quiet", "https://github.com/ricardoherediaj/football-analytics-tutorials", $fat)
}
Invoke-Step "git" @("-C", $fat, "checkout", "--quiet", "7ae865374d25eecbe46fe5331eed7bbdcaa16368")
Write-Output "ready: $Base"
