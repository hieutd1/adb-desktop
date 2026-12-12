#!/bin/sh
# Local developer build only. The SDK binary is copied for local testing.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked
app="target/debug/ADB Desktop.app/Contents"
mkdir -p "$app/MacOS/platform-tools" "$app/Resources"
cp -f target/debug/adb-desktop "$app/MacOS/adb-desktop"
adb_bin="${ADB_BIN:-${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb}"
if [ -x "$adb_bin" ]; then
    cp "$adb_bin" "$app/MacOS/platform-tools/adb"
    chmod +x "$app/MacOS/platform-tools/adb"
fi
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>adb-desktop</string>
<key>CFBundleIdentifier</key><string>dev.adb.desktop.debug</string>
<key>CFBundleName</key><string>ADB Desktop</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Info.plist"
