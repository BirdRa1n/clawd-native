# Stage 12 on macOS: the package

**Started on 2026-12-21** on branch `stage-05`, before stage 9, because until now the app only ran on the computer that built it.

## Done

- `packaging/macos.sh` makes `dist/Clawd Native.app` and `dist/Clawd-Native-<version>-macos-<arch>.dmg` (13 MB and 6.6 MB). The drawings are inside the app. The icon is this project's own character. It is `packaging/AppIcon.icon`, an Icon Composer document with light, dark and tinted colours, and needs Xcode 26 or later; macOS 14 and 15 show a flat light one made from it.
- *Open at login* works in the packaged app (macOS keeps the list and may ask the owner to allow it). It stays greyed out in a build run from `target/`.
- *Show in Dock* works. Opening the app again while it runs shows the pet and the Dashboard.
- One copy at a time for each home folder.
- *Disconnect from every tool…* in About takes the hooks, plugins and login item out, after asking. To be used before deleting the app.

Checked: the packaged app copied to another folder, with a temporary home, used only its own drawings, refused a second copy, took an event and used 14 MB asleep. `hdiutil verify` and `codesign --verify` pass.

## Not tested

*Open at login*, *Show in Dock*, opening the app again and *Disconnect from every tool…* by hand; terminal focus from the signed app (macOS asks permission again, as it is another app to it); another Mac.

## Waits for the owner

- **Signing and notarization.** The script signs only for this Mac. On another Mac, Gatekeeper refuses the app until it is signed with a *Developer ID Application* certificate and notarized (`CODESIGN_IDENTITY`, `NOTARY_PROFILE`). This Mac has only an *Apple Development* certificate.
- **The name.** `clawd-native` is provisional ([licensing and art](../06-licensing-and-art.md)); the bundle identifier is `dev.birdra1n.clawd-native`.

## Not done

Intel Macs. `ARCHS="arm64 x86_64" packaging/macos.sh` makes a DMG for each kind since 2026-12-22. Rust's `x86_64-apple-darwin` target is not installed on the owner's Mac, so only the *Release* workflow makes the Intel one, and nobody tried it on an Intel Mac.

The parity audit is in [its own file](../parity-audit.md).
