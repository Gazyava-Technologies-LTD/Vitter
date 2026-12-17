#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
ARCH="$(uname -m)"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$ROOT_DIR"
cargo build --release --manifest-path native/vitter_core/Cargo.toml
flutter build macos --release --no-tree-shake-icons

APP_PATH="build/macos/Build/Products/Release/vitter.app"
mkdir -p "$APP_PATH/Contents/Frameworks"
cp "native/target/release/libvitter_core.dylib" "$APP_PATH/Contents/Frameworks/libvitter_core.dylib"

STAGE="build/dmg_stage"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp -R "$APP_PATH" "$STAGE/Vitter.app"
ln -s /Applications "$STAGE/Applications"

OUT="build/Vitter-${VERSION}-${ARCH}.dmg"
rm -f "$OUT"
hdiutil create -volname "Vitter" -srcfolder "$STAGE" -ov -format UDZO "$OUT"
echo "Built $OUT"
