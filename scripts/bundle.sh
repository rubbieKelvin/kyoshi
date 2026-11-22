#!/bin/bash
# Builds dist/Kyoshi.app: the app, kyoshid and kyoshi-stt in one bundle, so macOS ties the microphone
# prompt to Kyoshi and the app can start the daemon from beside itself.
#
#   scripts/bundle.sh                          ad-hoc signed; runs on this Mac
#   SIGN_IDENTITY="Developer ID Application: Name (TEAMID)" scripts/bundle.sh   hardened runtime, for notarising
#
# Needs: Rust, Swift, pnpm. OUT=<dir> changes where the bundle goes.
set -euo pipefail
cd "$(dirname "$0")/.."

OUT="${OUT:-dist}"
APP="$OUT/Kyoshi.app"
IDENTITY="${SIGN_IDENTITY:--}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

echo "==> overlays (kyoshid embeds them when it is built)"
(cd overlay && pnpm install --frozen-lockfile >/dev/null && pnpm build >/dev/null)

echo "==> kyoshid and the app (release)"
cargo build --release -p kyoshi-daemon -p kyoshi-app

echo "==> kyoshi-stt (release)"
(cd helpers/kyoshi-stt && swift build -c release >/dev/null)

echo "==> assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/kyoshi "$APP/Contents/MacOS/Kyoshi"
cp target/release/kyoshid "$APP/Contents/MacOS/kyoshid"
cp helpers/kyoshi-stt/.build/release/kyoshi-stt "$APP/Contents/MacOS/kyoshi-stt"
sed "s/@VERSION@/$VERSION/g" packaging/Info.plist.in > "$APP/Contents/Info.plist"

ICONSET="$(mktemp -d)/Kyoshi.iconset"
swift scripts/make-icon.swift "$ICONSET"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Kyoshi.icns"

echo "==> signing (${IDENTITY/#-/ad-hoc})"
OPTS=(--force --sign "$IDENTITY" --entitlements packaging/Kyoshi.entitlements)
[ "$IDENTITY" != "-" ] && OPTS+=(--options runtime --timestamp)
# Inside out: the helpers first, then the bundle that contains them.
for bin in kyoshi-stt kyoshid Kyoshi; do
  codesign "${OPTS[@]}" "$APP/Contents/MacOS/$bin"
done
codesign "${OPTS[@]}" "$APP"
codesign --verify --deep --strict "$APP"

echo "==> $APP ($(du -sh "$APP" | cut -f1))"
