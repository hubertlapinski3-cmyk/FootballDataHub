#!/usr/bin/env bash
# One-time setup for "Fetch on this Mac" (Data Hub > Settings > League data).
# Creates a Python environment inside the app's data folder and fetches the pinned scraper. It uses the Google
# Chrome that is already installed (Playwright channel "chrome"), so no browser is downloaded.
set -euo pipefail
base="${1:-$HOME/Library/Application Support/Data Hub}"
mkdir -p "$base"
command -v python3 >/dev/null || { echo "python3 not found: install the Xcode command line tools (xcode-select --install)" >&2; exit 1; }
[ -d "/Applications/Google Chrome.app" ] || { echo "Google Chrome is not installed in /Applications" >&2; exit 1; }
python3 -m venv "$base/ingest-venv"
"$base/ingest-venv/bin/pip" install --quiet --upgrade pip
"$base/ingest-venv/bin/pip" install --quiet "pandas>=2.3.3" "playwright>=1.40"
if [ ! -d "$base/fat" ]; then
  git clone --filter=blob:none --quiet https://github.com/ricardoherediaj/football-analytics-tutorials "$base/fat"
fi
git -C "$base/fat" checkout --quiet 7ae865374d25eecbe46fe5331eed7bbdcaa16368
echo "ready: $base"
