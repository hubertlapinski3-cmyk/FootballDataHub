#!/usr/bin/env bash
# Builds "Data Hub.app" and DataHub.dmg for a MacBook (Apple silicon and Intel in one app).
# Run on a Mac with Rust installed:  bash scripts/build_macos.sh
# The app is ad-hoc signed, not notarised: the first time, right-click the app and choose Open.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(grep -m1 '^version' crates/hub-app/Cargo.toml | sed 's/.*"\(.*\)".*/\1/')"
dist="$root/dist"
app="$dist/Data Hub.app"
rm -rf "$dist"; mkdir -p "$dist"

archs=()
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  rustup target add "$t" >/dev/null 2>&1 || true
  if cargo build --release -p hub-app --bin datahub --target "$t"; then archs+=("target/$t/release/datahub"); fi
done
[ "${#archs[@]}" -gt 0 ] || { echo "no target built" >&2; exit 1; }

mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/scripts"
if [ "${#archs[@]}" -gt 1 ]; then lipo -create "${archs[@]}" -output "$app/Contents/MacOS/DataHub"; else cp "${archs[0]}" "$app/Contents/MacOS/DataHub"; fi
chmod +x "$app/Contents/MacOS/DataHub"
sed "s/__VERSION__/$version/g" crates/hub-app/macos/Info.plist > "$app/Contents/Info.plist"
# the scripts "Fetch on this Mac" runs live next to the app
cp scripts/ingest_leagues.py scripts/leagues.json scripts/mac_ingest_setup.sh scripts/scrape_whoscored.py "$app/Contents/Resources/scripts/"
mkdir -p "$app/Contents/Resources/scripts/data"
cp scripts/fetch_crests.py "$app/Contents/Resources/scripts/"
cp scripts/data/entity_clubs.tsv.gz scripts/data/club_aliases.tsv "$app/Contents/Resources/scripts/data/"

# icon: 1024 px PNG -> AppIcon.icns
icons="$dist/AppIcon.iconset"; mkdir -p "$icons"
for s in 16 32 128 256 512; do
  sips -z $s $s crates/hub-app/macos/icon_1024.png --out "$icons/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) crates/hub-app/macos/icon_1024.png --out "$icons/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/AppIcon.icns"
rm -rf "$icons"

codesign --force --deep --sign - "$app"

dmg_root="$dist/dmg"; mkdir -p "$dmg_root"
cp -R "$app" "$dmg_root/"
ln -s /Applications "$dmg_root/Applications"
hdiutil create -volname "Data Hub" -srcfolder "$dmg_root" -ov -format UDZO "$dist/DataHub.dmg" >/dev/null
rm -rf "$dmg_root"
echo "built $app and $dist/DataHub.dmg"
