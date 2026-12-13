#!/usr/bin/env bash
# Puts a double-clickable "Data Hub.app" where you want it: the Desktop by default, or any folder.
# The bundle is the same shape scripts/build_macos.sh produces (Info.plist, AppIcon.icns, the scripts the
# in-app "Fetch on this Mac" runs), just built from this machine's release binary in a few seconds.
#
#   bash scripts/install_app.sh                    # build, then install on the Desktop
#   bash scripts/install_app.sh --no-build         # reuse target/release/datahub as it is
#   bash scripts/install_app.sh --to ~/Documents   # somewhere else (a path, not a file)
#   bash scripts/install_app.sh --open             # install, then open it once
#
# The bundle holds a copy of the binary, so re-run this after a rebuild to refresh it. Nothing is loaded
# into launchd: the app starts when you click it and stays quit when you quit it.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

dest="$HOME/Desktop"
build=1
open_after=0
while [ $# -gt 0 ]; do
  case "$1" in
    --to) dest="${2:?--to needs a folder}"; shift 2 ;;
    --no-build) build=0; shift ;;
    --open) open_after=1; shift ;;
    -h|--help) sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [ "$build" = 1 ]; then
  cargo build --release -p hub-app --bin datahub
fi
bin="$root/target/release/datahub"
[ -x "$bin" ] || { echo "no release binary at $bin: run without --no-build" >&2; exit 1; }

version="$(grep -m1 '^version' crates/hub-app/Cargo.toml | sed 's/.*"\(.*\)".*/\1/')"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
app="$tmp/Data Hub.app"

mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/scripts/data"
cp "$bin" "$app/Contents/MacOS/DataHub"
chmod +x "$app/Contents/MacOS/DataHub"
sed "s/__VERSION__/$version/g" crates/hub-app/macos/Info.plist > "$app/Contents/Info.plist"

# icon: the 1024 px master in the repo, resized into an .icns
icons="$tmp/AppIcon.iconset"
mkdir -p "$icons"
for s in 16 32 128 256 512; do
  sips -z "$s" "$s" crates/hub-app/macos/icon_1024.png --out "$icons/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) crates/hub-app/macos/icon_1024.png --out "$icons/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/AppIcon.icns"

# the scripts the app's own ingest runs; each one is optional so a partial checkout still installs
for f in ingest_leagues.py leagues.json mac_ingest_setup.sh scrape_whoscored.py fetch_crests.py; do
  [ -f "scripts/$f" ] && cp "scripts/$f" "$app/Contents/Resources/scripts/"
done
for f in data/entity_clubs.tsv.gz data/club_aliases.tsv; do
  [ -f "scripts/$f" ] && cp "scripts/$f" "$app/Contents/Resources/scripts/data/"
done

codesign --force --deep --sign - "$app" >/dev/null 2>&1 || echo "ad-hoc signing skipped" >&2

mkdir -p "$dest"
rm -rf "${dest%/}/Data Hub.app"
cp -R "$app" "$dest/"
echo "installed ${dest%/}/Data Hub.app"
[ "$open_after" = 1 ] && open "${dest%/}/Data Hub.app"
