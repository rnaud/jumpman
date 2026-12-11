#!/bin/bash
# Run with a booted arm64 iPhone simulator UDID. Switches to Settings between activations.
set -euo pipefail
cd "$(dirname "$0")/.."
sim=${1:?pass a booted iPhone simulator UDID}
tmp=$(mktemp -d)
app="$tmp/WindowTest.app"
id="com.anf.jumpman.windowtest.p$$"
trap 'rm -rf "$tmp"' EXIT
mkdir "$app"
cp InfoBYOR.plist "$app/Info.plist"
for entry in CFBundleIdentifier:$id CFBundleExecutable:WindowTest CFBundleName:WindowTest CFBundleDisplayName:WindowTest CFBundleVersion:1 CFBundleShortVersionString:1.0; do
    plutil -replace "${entry%:*}" -string "${entry#*:}" "$app/Info.plist"
done
xcrun --sdk iphonesimulator clang -target arm64-apple-ios16.0-simulator \
    -isysroot "$(xcrun --sdk iphonesimulator --show-sdk-path)" -framework CoreGraphics -framework UIKit -framework Foundation \
    Sources/main.m tests/window-lifecycle.m -o "$app/WindowTest"
xcrun simctl install "$sim" "$app"
trap 'xcrun simctl uninstall "$sim" "$id"; rm -rf "$tmp"' EXIT
data=$(xcrun simctl get_app_container "$sim" "$id" data)
for step in 1 2 3; do
    if [[ $step != 1 ]]; then
        xcrun simctl launch "$sim" com.apple.Preferences
        sleep 1
    fi
    xcrun simctl launch "$sim" "$id"
    report="$data/tmp/step$step"
    for attempt in {1..100}; do
        [[ -f "$report" ]] && break
        sleep 0.1
    done
    cat "$report"
    grep -q '^PASS' "$report"
done
