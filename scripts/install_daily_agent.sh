#!/bin/bash
# Install the nightly Data Hub ingest as a launchd agent: 06:00 every day, logged to
# ~/Library/Logs/DataHub. Prints what it wrote and how to run it once by hand.
#
#   scripts/install_daily_agent.sh                 # uses this checkout and the default data folder
#   DATAHUB_ROOT=/path scripts/install_daily_agent.sh
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
root="${DATAHUB_ROOT:-$HOME/Library/Application Support/Data Hub}"
logs="${DATAHUB_LOGS:-$HOME/Library/Logs/DataHub}"
label="dev.datahub.pipeline"
plist="$HOME/Library/LaunchAgents/$label.plist"

chmod +x "$here/daily_pipeline.sh" "$here/daily_pipeline.py" "$here/sofascore_prefetch.py"
mkdir -p "$HOME/Library/LaunchAgents" "$logs"
if [ ! -d "$root" ]; then
  echo "no data folder at $root" >&2
  echo "run the app once and finish its setup first (Settings > Fetch on this Mac)" >&2
  exit 1
fi

sed -e "s|__WRAPPER__|$here/daily_pipeline.sh|g" \
    -e "s|__LOGS__|$logs|g" \
    -e "s|__ROOT__|$root|g" \
    -e "s|__HOME__|$HOME|g" \
    "$here/launchd/$label.plist" > "$plist"
plutil -lint "$plist" >/dev/null
echo "wrote $plist"

# reload: unload an older copy first so a re-install picks up the new paths
launchctl bootout "gui/$(id -u)/$label" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$plist"
launchctl enable "gui/$(id -u)/$label"
echo "loaded $label for $(id -un): daily at 06:00"
echo
echo "run it now:   launchctl kickstart -k gui/$(id -u)/$label"
echo "or by hand:   $here/daily_pipeline.sh"
echo "status:       launchctl print gui/$(id -u)/$label | head -20"
echo "logs:         $logs/daily-$(date +%F).log, $logs/summary-$(date +%F).json"
echo "uninstall:    $here/uninstall_daily_agent.sh"
