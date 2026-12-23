#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
BIN_PATH="$ROOT_DIR/target/release/mcclean-gui"
ICON_PATH="$ROOT_DIR/gui/assets/icon.icns"
APP_BUNDLE="$ROOT_DIR/target/release/McClean.app"
INSTALL_DEST="/Applications/McClean.app"

if [ ! -f "$BIN_PATH" ]; then
  echo "Building release binary..."
  cargo build --release -p mcclean-gui --manifest-path "$ROOT_DIR/Cargo.toml"
fi

rm -rf "$APP_BUNDLE"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"

cp "$BIN_PATH" "$APP_BUNDLE/Contents/MacOS/McClean"
chmod +x "$APP_BUNDLE/Contents/MacOS/McClean"

if [ -f "$ICON_PATH" ]; then
  cp "$ICON_PATH" "$APP_BUNDLE/Contents/Resources/icon.icns"
fi

cat > "$APP_BUNDLE/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>Spanish</string>
	<key>CFBundleDisplayName</key>
	<string>McClean</string>
	<key>CFBundleExecutable</key>
	<string>McClean</string>
	<key>CFBundleIconFile</key>
	<string>icon.icns</string>
	<key>CFBundleIdentifier</key>
	<string>com.pablomillansotelo.mcclean</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>McClean</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>0.2.0</string>
	<key>CFBundleVersion</key>
	<string>0.2.0</string>
	<key>LSMinimumSystemVersion</key>
	<string>13.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSRequiresAquaSystemAppearance</key>
	<false/>
</dict>
</plist>
EOF

codesign --force --deep --sign - "$APP_BUNDLE"

# Close any running McClean instance before replacing
pkill -x McClean 2>/dev/null || true
pkill -x mcclean-gui 2>/dev/null || true

rm -rf "$INSTALL_DEST"
cp -R "$APP_BUNDLE" "$INSTALL_DEST"
codesign --verify --deep --strict "$INSTALL_DEST"

echo "Installed: $INSTALL_DEST ($(du -sh "$INSTALL_DEST" | awk '{print $1}'))"
