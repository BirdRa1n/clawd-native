#!/bin/bash
# Makes "Clawd Native.app", its DMG and the zip that updates it in dist/. Nothing is published or installed.
#
#   packaging/macos.sh               signed for this Mac only (ad hoc)
#   ARCHS="arm64 x86_64" packaging/macos.sh
#                                    for both kinds of Mac in one program; each other kind needs
#                                    its Rust target, as `rustup target add x86_64-apple-darwin`
#   CODESIGN_IDENTITY="Developer ID Application: …" packaging/macos.sh
#   NOTARY_PROFILE=name              also notarizes, with a profile the owner saved with
#                                    `xcrun notarytool store-credentials`
#
# Needs Xcode 26 or later, not only its command line tools, for the icon.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/dev}"
identity="${CODESIGN_IDENTITY:--}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
archs="${ARCHS:-$(uname -m)}"
name="Clawd Native"
app="dist/$name.app"

if ! xcrun --find actool >/dev/null 2>&1; then
  echo "The icon needs Xcode 26 or later: install it, then xcode-select --switch /Applications/Xcode.app" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

have=$(rustup target list --installed)
built=()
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
    cargo build --release -p desktop
    program="$CARGO_TARGET_DIR/release/clawd-native"
    here="$program"
  else
    cargo build --release -p desktop --target "$target"
    program="$CARGO_TARGET_DIR/$target/release/clawd-native"
  fi
  built+=("$program")
done
if [ -z "${here:-}" ]; then
  echo "ARCHS must include this Mac's own, $(uname -m), which copies the drawings" >&2
  exit 1
fi
if [ ${#built[@]} -gt 1 ]; then
  lipo -create "${built[@]}" -output "$work/clawd-native"
  arch=universal
else
  cp "$here" "$work/clawd-native"
fi

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$work/clawd-native" "$app/Contents/MacOS/clawd-native"
cp -R "$("$here" drawings-folder)" "$app/Contents/Resources/themes"
cp LICENSE NOTICE.md "$app/Contents/Resources/"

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
  cp "$work/icon/$file" "$app/Contents/Resources/"
done

cat > "$app/Contents/Info.plist" <<PLIST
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
plutil -lint -s "$app/Contents/Info.plist"

stamp=(--timestamp)
[ "$identity" = "-" ] && stamp=(--timestamp=none)
codesign --force --options runtime "${stamp[@]}" --entitlements packaging/entitlements.plist --sign "$identity" "$app"
codesign --verify --strict "$app"

mkdir "$work/dmg"
cp -R "$app" "$work/dmg/"
ln -s /Applications "$work/dmg/Applications"
dmg="dist/Clawd-Native-$version-macos-$arch.dmg"
hdiutil create -quiet -ov -volname "$name" -srcfolder "$work/dmg" -format UDZO "$dmg"
if [ -n "${NOTARY_PROFILE:-}" ]; then
  xcrun notarytool submit "$dmg" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$dmg"
  xcrun stapler staple "$app"
fi
# After the ticket is in the app. The name is the one the installed apps look for.
zip="dist/Clawd-Native-$version-macos-$arch.zip"
rm -f "$zip"
ditto -c -k --keepParent "$app" "$zip"
echo "$dmg"
echo "$zip"
