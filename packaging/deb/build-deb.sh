#!/bin/bash
# Build rtool .deb from the release binary. Run from the repo root:
#   ./packaging/deb/build-deb.sh [version] [arch]
set -euo pipefail

VERSION="${1:-0.5.1}"
ARCH="${2:-amd64}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
STAGE="$ROOT/app/target/deb-stage"
PKG="$STAGE/rtool_${VERSION}_${ARCH}"

cargo build --release --manifest-path "$ROOT/app/Cargo.toml"

rm -rf "$PKG"
mkdir -p "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/share/applications" \
  "$PKG/usr/share/metainfo" \
  "$PKG/usr/share/icons/hicolor/scalable/apps" \
  "$PKG/usr/share/icons/hicolor/scalable/actions"

sed -e "s/^Version: .*/Version: $VERSION/" \
    -e "s/^Architecture: .*/Architecture: $ARCH/" \
    "$ROOT/packaging/deb/DEBIAN/control" > "$PKG/DEBIAN/control"
install -m 0755 "$ROOT/packaging/deb/DEBIAN/postinst" "$PKG/DEBIAN/postinst"

install -m 0755 "$ROOT/app/target/release/rtool" "$PKG/usr/bin/rtool"
install -m 0644 "$ROOT/data/org.rtool.App.desktop" "$PKG/usr/share/applications/org.rtool.App.desktop"
install -m 0644 "$ROOT/data/org.rtool.App.metainfo.xml" "$PKG/usr/share/metainfo/org.rtool.App.metainfo.xml"
install -m 0644 "$ROOT/data/icons/rtool.svg" "$PKG/usr/share/icons/hicolor/scalable/apps/rtool.svg"
install -m 0644 "$ROOT/data/icons/hicolor/scalable/actions/rtool-picker-symbolic.svg" \
  "$PKG/usr/share/icons/hicolor/scalable/actions/rtool-picker-symbolic.svg"
install -m 0644 "$ROOT/data/icons/hicolor/scalable/actions/rtool-screenshot-symbolic.svg" \
  "$PKG/usr/share/icons/hicolor/scalable/actions/rtool-screenshot-symbolic.svg"

dpkg-deb --root-owner-group --build "$PKG"
echo "Built: $PKG.deb"
