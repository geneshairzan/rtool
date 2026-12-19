#!/bin/bash
# Build toolbox .deb from the release binary. Run from the repo root:
#   ./packaging/deb/build-deb.sh [version] [arch]
set -euo pipefail

VERSION="${1:-0.1.0}"
ARCH="${2:-amd64}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
STAGE="$ROOT/app/target/deb-stage"
PKG="$STAGE/toolbox_${VERSION}_${ARCH}"

cargo build --release --manifest-path "$ROOT/app/Cargo.toml"

rm -rf "$PKG"
mkdir -p "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/share/applications" \
  "$PKG/usr/share/metainfo" \
  "$PKG/usr/share/icons/hicolor/scalable/apps"

sed -e "s/^Version: .*/Version: $VERSION/" \
    -e "s/^Architecture: .*/Architecture: $ARCH/" \
    "$ROOT/packaging/deb/DEBIAN/control" > "$PKG/DEBIAN/control"
install -m 0755 "$ROOT/packaging/deb/DEBIAN/postinst" "$PKG/DEBIAN/postinst"

install -m 0755 "$ROOT/app/target/release/toolbox" "$PKG/usr/bin/toolbox"
install -m 0644 "$ROOT/data/org.toolbox.App.desktop" "$PKG/usr/share/applications/org.toolbox.App.desktop"
install -m 0644 "$ROOT/data/org.toolbox.App.metainfo.xml" "$PKG/usr/share/metainfo/org.toolbox.App.metainfo.xml"
install -m 0644 "$ROOT/data/icons/toolbox.svg" "$PKG/usr/share/icons/hicolor/scalable/apps/toolbox.svg"

dpkg-deb --root-owner-group --build "$PKG"
echo "Built: $PKG.deb"
