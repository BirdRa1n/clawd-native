#!/bin/bash
# Makes "Clawd Native.app", and for each kind of Mac a DMG and the zip that updates it, in dist/.
# Nothing is published or installed.
#
#   packaging/macos.sh               for this kind of Mac, signed for this Mac only (ad hoc)
#   ARCHS="arm64 x86_64" packaging/macos.sh
#                                    for Apple silicon and for Intel, apart; each other kind needs
#                                    its Rust target, as `rustup target add x86_64-apple-darwin`.
#                                    Also a zip for both, with no DMG: versions up to 0.1.1 update
#                                    only to that one
#   FEATURES=test-updates packaging/macos.sh
#                                    for trying an update (docs/releasing.md); never published
#   CODESIGN_IDENTITY="Developer ID Application: …" packaging/macos.sh
#   NOTARY_PROFILE=name              also notarizes, with a profile the owner saved with
#                                    `xcrun notarytool store-credentials`
#
# Needs Xcode 26 or later, not only its command line tools, for the icon, and the network for
# Clawd Alive: its art is not in this repository (docs/06-licensing-and-art.md). packaging/dmg has
# how the window of the DMG looks.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/dev}"
identity="${CODESIGN_IDENTITY:--}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
archs="${ARCHS:-$(uname -m)}"
features="${FEATURES:-}"
name="Clawd Native"

if ! xcrun --find actool >/dev/null 2>&1; then
  echo "The icon needs Xcode 26 or later: install it, then xcode-select --switch /Applications/Xcode.app" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

have=$(rustup target list --installed)
programs=()
for arch in $archs; do
  case "$arch" in
    arm64) target=aarch64-apple-darwin ;;
    x86_64) target=x86_64-apple-darwin ;;
    *) echo "Unknown kind of Mac: $arch (arm64 or x86_64)" >&2; exit 1 ;;
  esac
  if ! grep -qx "$target" <<<"$have"; then
    echo "Rust cannot build for $arch yet: rustup target add $target" >&2
    exit 1
  fi
  if [ "$arch" = "$(uname -m)" ]; then
    # The same folder as an ordinary build, so nothing is built twice.
    cargo build --release -p desktop --features "$features"
    program="$CARGO_TARGET_DIR/release/clawd-native"
    here="$program"
  else
    cargo build --release -p desktop --features "$features" --target "$target"
    program="$CARGO_TARGET_DIR/$target/release/clawd-native"
  fi
  programs+=("$program")
done
if [ -z "${here:-}" ]; then
  echo "ARCHS must include this Mac's own, $(uname -m), which copies the drawings" >&2
  exit 1
fi

# Everything but the program, which is all that differs.
base="$work/base/$name.app"
mkdir -p "$base/Contents/MacOS" "$base/Contents/Resources" dist
cp -R "$("$here" drawings-folder)" "$base/Contents/Resources/themes"
cp LICENSE NOTICE.md "$base/Contents/Resources/"
# The pet of the first run, checked against the hash of the catalogue that comes with the app.
"$here" bundle-pet "$base/Contents/Resources/bundled"
mkdir "$work/pet"
unzip -q "$base/Contents/Resources/bundled/clawd-alive.zip" -d "$work/pet"
swift packaging/dmg/background.swift packaging/dmg/background.svg "$work/pet" \
  "$work/pet/clawd-alive/assets/clawd-idle-follow.svg"
tiffutil -cathidpicheck "$work/pet/1.png" "$work/pet/2.png" -out "$work/pet/large.tiff"
tiffutil -lzw "$work/pet/large.tiff" -out "$work/background.tiff"

# Assets.car has the layers, which macOS 26 and later draw as light, dark, clear or tinted, and
# flat images for macOS 14 and 15. AppIcon.icns is for whatever reads neither.
mkdir "$work/icon"
xcrun actool packaging/AppIcon.icon --compile "$work/icon" --app-icon AppIcon \
  --platform macosx --target-device mac --minimum-deployment-target 14.0 \
  --output-partial-info-plist "$work/icon.plist" --errors --warnings >"$work/icon.log" || {
  cat "$work/icon.log" >&2
  exit 1
}
for file in Assets.car AppIcon.icns; do
  if [ ! -f "$work/icon/$file" ]; then
    cat "$work/icon.log" >&2
    echo "The icon was not made: it needs Xcode 26 or later" >&2
    exit 1
  fi
  cp "$work/icon/$file" "$base/Contents/Resources/"
done

cat > "$base/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>dev.birdra1n.clawd-native</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleExecutable</key><string>clawd-native</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleIconName</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>pt-BR</string></array>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSUIElement</key><true/>
  <key>CFBundleURLTypes</key><array><dict>
    <key>CFBundleURLName</key><string>Codex Pet import</string>
    <key>CFBundleURLSchemes</key><array><string>clawd</string></array>
  </dict></array>
  <key>LSMultipleInstancesProhibited</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSAppleEventsUsageDescription</key><string>Brings the terminal of a session to the front, or opens one to go on with it.</string>
  <key>NSLocalNetworkUsageDescription</key><string>Lets a phone you paired follow your sessions.</string>
</dict></plist>
PLIST
plutil -lint -s "$base/Contents/Info.plist"

stamp=(--timestamp)
[ "$identity" = "-" ] && stamp=(--timestamp=none)

# The app of one kind of Mac, from its program. Its place goes in $app.
make_app() {
  local kind=$1 program=$2
  app="$work/$kind/$name.app"
  mkdir "$work/$kind"
  cp -R "$base" "$app"
  cp "$program" "$app/Contents/MacOS/clawd-native"
  codesign --force --options runtime "${stamp[@]}" --entitlements packaging/entitlements.plist --sign "$identity" "$app"
  codesign --verify --strict "$app"
}

notarize() {
  xcrun notarytool submit "$1" --keychain-profile "$NOTARY_PROFILE" --wait
}

# The names are those the installed apps look for (crates/updates/src/release.rs).
make_zip() {
  local zip="dist/Clawd-Native-$version-macos-$1.zip"
  rm -f "$zip"
  ditto -c -k --keepParent "$app" "$zip"
  echo "$zip"
}

# .DS_Store has where the icons are and finds the background by the names of the volume and of the
# file, so neither can change without packaging/dmg/draw.sh.
make_dmg() {
  local kind=$1 dmg="dist/Clawd-Native-$version-macos-$1.dmg" window="$work/$1-dmg"
  mkdir -p "$window/.background"
  cp -R "$app" "$window/"
  ln -s /Applications "$window/Applications"
  cp "$work/background.tiff" "$window/.background/"
  cp packaging/dmg/DS_Store "$window/.DS_Store"
  hdiutil create -quiet -ov -volname "Install $name" -srcfolder "$window" -fs HFS+ -format UDZO "$dmg"
  if [ -n "${NOTARY_PROFILE:-}" ]; then
    notarize "$dmg"
    xcrun stapler staple "$dmg"
    xcrun stapler staple "$app"
  fi
  echo "$dmg"
}

at=0
for arch in $archs; do
  case "$arch" in
    arm64) kind=apple-silicon ;;
    x86_64) kind=intel ;;
  esac
  make_app "$kind" "${programs[$at]}"
  make_dmg "$kind"
  # After the ticket is in the app.
  make_zip "$kind"
  if [ "$arch" = "$(uname -m)" ]; then
    rm -rf "dist/$name.app"
    cp -R "$app" dist/
  fi
  at=$((at + 1))
done

if [ ${#programs[@]} -gt 1 ]; then
  lipo -create "${programs[@]}" -output "$work/both"
  make_app universal "$work/both"
  if [ -n "${NOTARY_PROFILE:-}" ]; then
    ditto -c -k --keepParent "$app" "$work/both.zip"
    notarize "$work/both.zip"
    xcrun stapler staple "$app"
  fi
  make_zip universal
fi
