# Packaging plan

Status: planned on 2026-12-22, not started. This is a temporary note. Delete it when the work is done.

## Where things stand

- v0.1.0 is released, privately, as a Windows `.zip` and a Linux `.tar.gz` of about 200 MB each. Each holds one binary with everything embedded.
- `.github/workflows/release.yml` builds on `windows-latest` and `ubuntu-24.04` and publishes when a `v*` tag matches the version in `app/Cargo.toml`. A manual run builds without publishing.
- No store: no Flathub, Snap Store, Microsoft Store, winget or Mac App Store.

## To add

| Format | For | Tool |
|---|---|---|
| AppImage | Most Linux desktops, without installation | `appimagetool` 1.9.1 or later, whose runtime does not need libfuse2 |
| `.deb` | Ubuntu, Debian, Mint | nFPM (2.49.2 when checked) |
| `.rpm` | Fedora, openSUSE | nFPM, from the same settings file |
| macOS `.dmg` | macOS | `.app` bundle, then `hdiutil` |

Keep the `.zip` and `.tar.gz`. A Windows installer and an Arch package can follow later.

## Linux

- The v0.1.0 binary refers to glibc 2.39 (`pidfd_spawnp`, `pidfd_getpid`), so it needs Ubuntu 24.04. Its next highest need is 2.35 (`hypotf`). Build in an `ubuntu:22.04` container to reach Ubuntu 22.04 and Debian 12. This is expected, not tested.
- Do not use the `ubuntu-22.04` runner: GitHub retires it on 2027-04-17 (actions/runner-images#14254).
- The app loads its window libraries at run time, so `ldd` and the packaging tools miss them. List them by hand. Seen loaded on X11: `libX11`, `libX11-xcb`, `libXcursor`, `libXi`, `libxkbcommon`, `libxkbcommon-x11`, `libGL`. Wayland also uses `libwayland-client`, `libwayland-egl` and `libEGL`. Look up the package names for Debian and Fedora.
- Add a `.desktop` file and the icon (`app/assets/icon.png`). Name the file `super-calculator.desktop`, to match the app ID that the calculator windows set.
- Make the packages in the publish job from the one Linux binary. That avoids uploading four more 200 MB artifacts per run.

## macOS

Nothing has been built or tried on macOS, and there is no Mac here to test on.

- Runners: `macos-15` or `macos-26` for Apple silicon and `macos-15-intel` or `macos-26-intel` for Intel. Minutes on a private repository cost about 10 times those of Linux, so build only for tags, and start with Apple silicon.
- Make an `.app` with an `Info.plist` and an `.icns` made from `icon.png`, then a `.dmg`.
- Real size: `app/src/ruler.rs` reads `/sys/class/drm` on everything but Windows, so on macOS it finds nothing. Use `CGDisplayScreenSize`. Until then the user can correct the scale with Check.
- Saved memory goes to `~/.config/super-calculator` (`app/src/saves.rs`). It should work, but `~/Library/Application Support` is the usual place. Decide before the first macOS release, because moving it later needs a migration.
- eframe uses `glow` (OpenGL) on everything but Windows. Apple deprecated OpenGL, so consider `wgpu` with Metal.
- Without a paid Apple Developer account the app is not notarized, and macOS blocks its first start until the user allows it. Apple silicon needs at least an ad-hoc signature (`codesign -s -`).

## Release candidates

- Set the version to `0.1.1-rc.1` in `app/Cargo.toml` and `Cargo.lock`, then tag `v0.1.1-rc.1`. The tag check already accepts this.
- The publish step must pass `--prerelease` to `gh release create` when the tag contains `-`. It does not yet.

## Done when

1. Each package installs and starts, and a calculator opens, on: Ubuntu 22.04 and 24.04 (`.deb`), Fedora (`.rpm`), all three (AppImage), and a Mac (`.dmg`).
2. The menu entry and icon show, and a saved calculator continues after an update.
3. The README lists the formats and the systems they need.

## Known issues to consider for the same version

- The multiplication key of a number pad does nothing.
- Real size, Fit, Check and Reset have not been clicked on Windows in a test, nor Check on Linux.
- One waiting calculator used about 30% of a processor core on Windows.
