#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$ROOT_DIR"
cargo build --release --manifest-path native/vitter_core/Cargo.toml
flutter build linux --release --no-tree-shake-icons

BUNDLE_DIR="build/linux/x64/release/bundle"
cp "native/target/release/libvitter_core.so" "$BUNDLE_DIR/lib/libvitter_core.so"

STAGE="build/deb_stage"
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/opt/vitter" "$STAGE/usr/bin" "$STAGE/usr/share/applications"

cp -a "$BUNDLE_DIR/." "$STAGE/opt/vitter/"
ln -sf /opt/vitter/vitter "$STAGE/usr/bin/vitter"

cat > "$STAGE/usr/share/applications/vitter.desktop" <<'EOF'
[Desktop Entry]
Name=Vitter
Comment=Standalone cross-platform Viber desktop client
Exec=/usr/bin/vitter
Type=Application
Categories=Network;InstantMessaging;
Terminal=false
EOF

cat > "$STAGE/DEBIAN/control" <<EOF
Package: vitter
Version: ${VERSION}
Section: net
Priority: optional
Architecture: ${ARCH}
Depends: libgtk-3-0, libsqlite3-0, libnotify-bin
Maintainer: Gitveu <168861277+Gitveu@users.noreply.github.com>
Description: Standalone cross-platform desktop client for Viber
 Built with Flutter and an autonomous Rust protocol core (vitter_core).
EOF

OUT="build/vitter_${VERSION}_${ARCH}.deb"
dpkg-deb --build "$STAGE" "$OUT"
echo "Built $OUT"
