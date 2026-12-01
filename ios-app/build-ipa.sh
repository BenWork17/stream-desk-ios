#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
BUILD_DIR="$SCRIPT_DIR/build"
APP_DIR="$BUILD_DIR/Payload/StreamDesk.app"

rm -rf "$BUILD_DIR"
mkdir -p "$APP_DIR"

SDK_PATH="$(xcrun --sdk iphoneos --show-sdk-path)"
echo "Using iOS SDK: $SDK_PATH"

# Compile pure Objective-C arm64 binary targeting iOS 12.0+ (iPad Air 1 compatible)
xcrun --sdk iphoneos clang \
  -isysroot "$SDK_PATH" \
  -arch arm64 \
  -mios-version-min=12.0 \
  -O2 \
  -Wall \
  -Wextra \
  -Wno-unused-parameter \
  -fobjc-arc \
  -framework UIKit \
  -framework Foundation \
  -framework WebKit \
  -framework AVFoundation \
  -framework CoreMedia \
  -framework CoreGraphics \
  -framework QuartzCore \
  "$SCRIPT_DIR/src/main.m" \
  "$SCRIPT_DIR/src/UsbBridge.m" \
  "$SCRIPT_DIR/src/DirectVideoBridge.m" \
  "$SCRIPT_DIR/src/AppDelegate.m" \
  -o "$APP_DIR/StreamDesk"

cp "$SCRIPT_DIR/Resources/Info.plist" "$APP_DIR/Info.plist"

# Generate iPhone & iPad Retina icons from repo icon.png
ICON_SRC="$ROOT_DIR/src/web/icon.png"
if [ -f "$ICON_SRC" ]; then
  sips -z 120 120 "$ICON_SRC" --out "$APP_DIR/AppIcon60x60@2x.png" >/dev/null
  sips -z 180 180 "$ICON_SRC" --out "$APP_DIR/AppIcon60x60@3x.png" >/dev/null
  sips -z 152 152 "$ICON_SRC" --out "$APP_DIR/AppIcon76x76@2x.png" >/dev/null
fi

# Compile LaunchScreen storyboard for native full-screen Retina 2048x1536 on iPad Air 1
xcrun ibtool \
  --errors --warnings --notices \
  --minimum-deployment-target 12.0 \
  --output-format human-readable-text \
  --compile "$APP_DIR/LaunchScreen.storyboardc" \
  "$SCRIPT_DIR/Resources/LaunchScreen.storyboard"

# Package unsigned IPA ready for Sideloadly / AltStore / AppSync
cd "$BUILD_DIR"
zip -qry "$BUILD_DIR/StreamDesk-iOS12.ipa" Payload

echo "Built IPA successfully:"
ls -lh "$BUILD_DIR/StreamDesk-iOS12.ipa"
file "$APP_DIR/StreamDesk"
otool -l "$APP_DIR/StreamDesk" | grep -A 3 -E "LC_VERSION_MIN_IPHONEOS|LC_BUILD_VERSION|LC_DYLD" | head -n 20 || true
