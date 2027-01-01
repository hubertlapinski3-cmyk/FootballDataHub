#!/bin/bash
# The nightly ingest as launchd runs it: same steps as `python3 scripts/daily_pipeline.py`, with the
# Python of the app's data folder and one log file per day.
#
#   DATAHUB_ROOT   the app's data folder (default: ~/Library/Application Support/Data Hub)
#   DATAHUB_PYTHON Python with Playwright (default: <root>/ingest-venv/bin/python)
#   DATAHUB_LOGS   where the logs go (default: ~/Library/Logs/DataHub)
#
# Any argument is passed through to daily_pipeline.py, e.g. `--league pro-league --max-matches 2`.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="${DATAHUB_ROOT:-$HOME/Library/Application Support/Data Hub}"
logs="${DATAHUB_LOGS:-$HOME/Library/Logs/DataHub}"
py="${DATAHUB_PYTHON:-$root/ingest-venv/bin/python}"
[ -x "$py" ] || py="$(command -v python3)"
mkdir -p "$logs"
# launchd starts with a bare PATH: give the run the usual tool locations
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
export DATAHUB_ROOT="$root"
"$py" "$here/daily_pipeline.py" --root "$root" --log-dir "$logs" "$@" 2>&1 | tee -a "$logs/launchd.log"
exit "${PIPESTATUS[0]}"
