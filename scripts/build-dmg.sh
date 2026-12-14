#!/usr/bin/env bash
# Package target/release/bundle/rust-git-gui.app (from build-app.sh) into a
# drag-to-Applications disk image, target/release/bundle/rust-git-gui-<version>.dmg,
# with its SHA-256 next to it.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
BUNDLE=target/release/bundle
APP=$BUNDLE/rust-git-gui.app
DMG=$BUNDLE/rust-git-gui-$VERSION.dmg
if [[ ! -d $APP ]]; then
    echo "No $APP; run scripts/build-app.sh first." >&2
    exit 1
fi

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"

rm -f "$DMG"
hdiutil create -quiet -volname "rust-git-gui $VERSION" -srcfolder "$STAGE" \
    -fs HFS+ -format UDZO -ov "$DMG"
hdiutil verify -quiet "$DMG"
(cd "$BUNDLE" && shasum -a 256 "$(basename "$DMG")" >"$(basename "$DMG").sha256")
echo "Built $DMG"
cat "$DMG.sha256"
