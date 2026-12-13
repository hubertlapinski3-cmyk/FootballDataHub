#!/bin/bash
# Remove the nightly Data Hub ingest agent. Logs and summaries stay in ~/Library/Logs/DataHub.
set -uo pipefail
label="dev.datahub.pipeline"
plist="$HOME/Library/LaunchAgents/$label.plist"
launchctl bootout "gui/$(id -u)/$label" 2>/dev/null || true
rm -f "$plist"
echo "removed $label (logs kept in ${DATAHUB_LOGS:-$HOME/Library/Logs/DataHub})"
