# Platforms

Primary: macOS (universal bundle, `scripts/build_macos.sh`, `.github/workflows/macos-app.yml`).

Adaptive: the UI picks Compact, Regular or Wide from window width (`crates/hub-app/src/layout.rs`). Windows and Linux use the Regular and Wide layouts as is. New screens add a wide variant through `layout::columns` and `App::in_column`.

## Choosing a build

Both builds come from one codebase and one branch. Push to any branch: `android-apk` runs and leaves the `DataHub-apk` artifact. Actions > macos-app > Run workflow (or push a `v*` tag): `DataHub-macOS` holds `DataHub.dmg`. Both read the league data from the `data-catalog` branch; only the Mac build can also fetch WhoScored itself (Settings > League data > Fetch on this Mac).

## Android (side project)

Built in CI by `.github/workflows/android-apk.yml` with `cargo apk build -p hub-app --lib --release`. NativeActivity, GLES 3, min SDK 26. Compact layout. Built-in browser fallback via `WebFetch.java` compiled to DEX by `scripts/build_webfetch_dex.sh`. League data uses the download source only.

## iOS (planned)

Not implemented. hub-core has no platform code. Plan: an iOS target for hub-app through eframe with winit's iOS backend, Compact layout, download source only, touch targets 48 pt, safe-area insets in place of `android_bridge`.

## Windows (planned)

Data dir `%APPDATA%\Data Hub` is set. Open items: Mac-ingest source (venv `Scripts\python.exe`, Chrome path, PowerShell setup script), installer, a CI smoke build.
