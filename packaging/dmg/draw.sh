#!/bin/bash
# Makes DS_Store again, after the places below change. It
# opens a window of the Finder for some seconds, and macOS may ask to allow that.
set -euo pipefail
cd "$(dirname "$0")"
name="Clawd Native"
# As in packaging/macos.sh. Its place is written in DS_Store, so it must be free.
volume="/Volumes/Install $name"
if [ -e "$volume" ]; then
  echo "Eject \"Install $name\" first" >&2
  exit 1
fi
# Written there too, so not in a folder with the name of an account.
work=$(mktemp -d /private/tmp/clawd-dmg.XXXXXX)
disk=""
trap '[ -z "$disk" ] || hdiutil detach -quiet -force "$disk"; rm -rf "$work"' EXIT

# Without the pet, which packaging/macos.sh adds to the picture of each package.
swift background.swift background.svg "$work"
tiffutil -cathidpicheck "$work/1.png" "$work/2.png" -out "$work/background.tiff"

# A volume with the names of the real one; the app in it is only a folder.
mkdir -p "$work/window/.background" "$work/window/$name.app/Contents"
cp "$work/background.tiff" "$work/window/.background/"
ln -s /Applications "$work/window/Applications"
hdiutil create -quiet -volname "Install $name" -srcfolder "$work/window" -fs HFS+ -format UDRW "$work/window.dmg"
disk=$(hdiutil attach -readwrite -noautoopen "$work/window.dmg" | awk '/^\/dev/ {print $1; exit}')
osascript <<SCRIPT
set place to POSIX file "$volume" as alias
set landscape to POSIX file "$volume/.background/background.tiff" as alias
tell application "Finder"
  open place
  delay 1
  set shown to front Finder window
  if (creation date of (target of shown as alias)) is not (creation date of place) then error "another window is in front"
  set current view of shown to icon view
  set toolbar visible of shown to false
  set statusbar visible of shown to false
  set bounds of shown to {240, 160, 900, 608}
  set choices to icon view options of shown
  set arrangement of choices to not arranged
  set icon size of choices to 112
  set text size of choices to 13
  set background picture of choices to landscape
  set position of item "$name.app" of target of shown to {165, 206}
  set position of item "Applications" of target of shown to {495, 206}
  update target of shown without registering applications
  delay 2
  close shown
end tell
SCRIPT
for _ in 1 2 3 4 5 6 7 8 9 10; do
  sync
  [ -s "$volume/.DS_Store" ] && break
  sleep 1
done
sleep 2
cp "$volume/.DS_Store" DS_Store
chmod 644 DS_Store
