#!/bin/sh
# Builds "dist/Xiaomi G Pro 27i Controller.app" on an Apple Silicon Mac. Needs Xcode's command line tools and Rust.
# CORE=path uses an engine that is already built; DEMO=1 adds the self-portraits.
set -e
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
T=aarch64-apple-darwin
if [ -z "$CORE" ]; then
    MACOSX_DEPLOYMENT_TARGET=26.0 RUSTFLAGS="--remap-path-prefix=$PWD=src --remap-path-prefix=$HOME=home" cargo build --release --locked --lib --target $T
    CORE=target/$T/release/libcontrol_xiaomi_core.a
fi
APP="dist/Xiaomi G Pro 27i Controller.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
SOURCES="mac/main.swift mac/Engine.swift mac/Controls.swift mac/Panel.swift mac/Window.swift"
[ -z "$DEMO" ] || SOURCES="$SOURCES mac/Shots.swift"
swiftc -O -whole-module-optimization -swift-version 5 -target arm64-apple-macos26.0 ${DEMO:+-D DEMO} -import-objc-header mac/core.h $SOURCES "$CORE" \
    -framework IOKit -framework CoreFoundation -framework CoreGraphics -framework ServiceManagement -o "$APP/Contents/MacOS/control-xiaomi"
strip -x "$APP/Contents/MacOS/control-xiaomi"
cp mac/app.icns LICENSE "$APP/Contents/Resources/"
cp -r licenses "$APP/Contents/Resources/" && rm -f "$APP/Contents/Resources/licenses/generate.py"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.koge97.ControlXiaomi</string>
<key>CFBundleName</key><string>Xiaomi G Pro 27i Controller</string>
<key>CFBundleExecutable</key><string>control-xiaomi</string>
<key>CFBundleIconFile</key><string>app</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$V</string>
<key>CFBundleVersion</key><string>$V</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleLocalizations</key><array><string>en</string><string>es</string></array>
<key>LSMinimumSystemVersion</key><string>26.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
<key>NSHumanReadableCopyright</key><string>Koge, GPL 3.0</string>
</dict></plist>
P
codesign --force --sign - "$APP"
echo "$APP"
