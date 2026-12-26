# Releasing a version

Installed apps read `update.json` of the latest published release. They install only what is signed by the key of this project, and only after the owner of the computer reads the notes and agrees.

## Steps

1. Set the version in `Cargo.toml` (`1.2.3`, numbers only) and run `cargo check`, which updates `Cargo.lock`.
2. Write the notes: `releases/<version>.en.md` and `releases/<version>.pt-BR.md`. Plain text and `- ` lists, up to 900 letters and 14 lines, as the notice does not scroll.
3. Merge into `main`, then tag that commit: `git tag v<version>` and `git push origin v<version>`.
4. The *Release* workflow makes the packages, signs them and writes a **draft** of the release. Nobody sees it yet.
5. Install the packages of the draft on Windows (`…-setup.exe`) and on a Mac (`…-apple-silicon.dmg`, and `…-intel.dmg` where there is one), and open them.
6. Publish the draft as an ordinary release, **not** as a pre-release: GitHub leaves those out of *latest*, and no app would hear of it. Betas are `0.x` versions.

A version is never offered to an app that has the same or a newer one. To take one back, publish a newer one.

## The key

An Ed25519 pair made with `tools/update-key.cjs`. The public half is in the app (`crates/updates/src/public_key.txt`). The private half is the secret `UPDATE_SIGNING_KEY` of the GitHub environment `release`, which only `v*` tags can use, and in a copy the owner keeps outside the repository.

- Whoever has it can make updates that installed apps accept. Never commit it or paste it anywhere.
- Without it, installed apps accept no more updates: their owners would have to install a new version by hand.
- To change it, publish a version signed with the old key that has the new public key, and only then replace the secret. Apps that skipped that version cannot update by themselves.

It is not a code signing certificate: Windows SmartScreen and macOS Gatekeeper still warn on the first installation.

## The two addresses

From 0.1.4 on, an app looks for releases in `BirdRa1n/clawd-native` and in `BirdRa1n/ClawdNative`, and takes the newest (`REPOSITORIES` in `crates/updates/src/release.rs`). It also follows GitHub from one name to the other. Until the second one exists, its 404 is ignored.

Versions up to 0.1.3 know only `clawd-native` and refuse to be sent on. If the repository gets the new name, they stop hearing of updates, and their owners have to install a newer version by hand. To leave nobody behind:

- wait until most people have 0.1.4 before giving it the new name; or
- make `ClawdNative` a second repository, and leave 0.1.4 as the latest release of `clawd-native`: older apps get that one first and find the rest from there.

After a change of name, never make another repository called `clawd-native`: GitHub would stop sending on from it. The new repository needs the same signing key, in an environment `release` of its own if it is a second one.

## How an app changes itself

`crates/updates` has the rules and `apps/desktop/src/updating.rs` the steps:

1. The app downloads the package to `~/.clawd-native/updates`, checks its size and SHA-256 and unpacks it.
2. It starts the new version as `clawd-native apply-update <place of the app>` and ends.
3. The new version waits for `running.lock`, moves the old files aside, puts its own in place and opens the app.
4. The app removes `update-starting` once it runs. If it does not within 90 seconds, or it ends at once, the old files go back and the old version opens and says why.

Later versions must keep `apply-update` and `update-starting` working, as the versions before them count on both.

On Windows step 3 also writes the new version in *Installed apps*. An installation of 0.1.0 or 0.1.1, made by scripts, gets the uninstaller of the app there and loses the scripts.

## The installer and updates

`…-windows-x64-setup.exe` is only for people: `update.json` does not name it, and installed apps read the `.zip`. Both must be in the release. The installer and an update agree on this:

- Whoever changes the files holds `running.lock`, so that the app is closed and nothing opens it meanwhile.
- Both change them with `updates::Swap`, through `.clawd-native-update` in the folder of the app.
- What the app has in its folder is listed in `crates/updates/src/place.rs`. A new name beside `clawd-native.exe` and `resources` has to go in that list, or taking the app away leaves it.
- The installer asks an open app to close; versions before 0.1.2 do not know the question and are stopped.
- *Installed apps* counts on `clawd-native.exe uninstall [--quiet]`.

## The packages for the Mac

| File | For |
|---|---|
| `…-macos-apple-silicon.dmg`, `…-macos-intel.dmg` | People: each kind of Mac has its own |
| `…-macos-apple-silicon.zip`, `…-macos-intel.zip` | Updates: an installed app asks for its own kind |
| `…-macos-universal.zip` | Updates of 0.1.1 and before, which ask only for this one. It has both programs, and its next update is the one of the Mac's kind |

The universal zip can go when nobody has 0.1.1 any more: those apps would then say that there is nothing for their computer.

The window of the DMG is in `packaging/dmg`. `macos.sh` draws its background each time, from `background.svg` and the pet it downloaded, with `background.swift`. `DS_Store` has the places of the icons, and finds the background by the name of the volume, *Install Clawd Native*. To change the places, run `draw.sh` on a Mac again.

## The pet in the packages

Both packaging scripts run `clawd-native bundle-pet`, which needs the network and takes the version of Clawd Alive in `crates/extras/src/catalog_snapshot.json`. If GitHub no longer has that file, or it is another one, the packaging stops.

## Trying an update without publishing

Build two versions with `packaging\windows.ps1 -Features test-updates`, and start the older one with `CLAWD_TEST_RELEASE` as a folder that has `public` (the public key of a test pair), the newer packages and the `update.json` that `tools/sign-release.cjs` wrote for them. Use another `USERPROFILE`, and `CLAWD_TEST_PLACES` as an empty folder: the shortcuts go there and the registry entries in `HKCU\Software\Clawd Native Tests\<its name>`, not where Windows looks. The installer of such a build does the same. Never publish a build with this feature.

On a Mac, build with `FEATURES=test-updates packaging/macos.sh`. macOS opens the new version by itself, so the variables of the terminal do not reach it. Change the `Info.plist` of both versions and sign them again with `codesign`, without `--options runtime`:

- another `CFBundleIdentifier`, or macOS brings an installed app to the front instead;
- `CLAWD_TEST_RELEASE` in `LSEnvironment`;
- another home. **`HOME` in `LSEnvironment` does not work:** macOS puts the real one back, and the test runs on your own settings. What works is a small library that sets it when the program starts, named there as `DYLD_INSERT_LIBRARIES`. Look for `running.lock` in the temporary home before going on.
