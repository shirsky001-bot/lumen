# Lumen

A fast, customizable Android launcher written in Rust.

- **Presets:** Minimal Mono (fork default), Nothing, Pixel, iOS. One tap restyles icons, clock, dock, drawer and colors; then change anything.
- **Fast:** Rust + OpenGL (egui). App icons load on worker threads and live as GPU textures.
- **Offline:** this fork has no INTERNET permission, no update checker and no network code. Install new APKs by hand.

## Install

Build the APK (below) or download one from a release, install it, then Settings → Phone → *Make Lumen the home app*.
Android 8.0+, arm64.

## Build

Needs Rust with the `aarch64-linux-android` target, `cargo-ndk`, the Android SDK (build-tools, platform 35, NDK) a JDK 17 and the Kotlin compiler (`kotlinc` on PATH or `KOTLINC=...`; only the notification panel and lock screen are Kotlin, the stdlib is shrunk by R8 from build-tools).

```sh
scripts/build-apk.sh        # signs with the debug key unless LUMEN_KS* are set
```

## Release

1. Bump `version` in `Cargo.toml`, add `release-notes/<version>.md`.
2. `git tag v<version> && git push --tags`. CI builds, signs and publishes the APK.

Only a few lines of Java exist (`java/`): the install-result receiver and one UI-thread window call. Everything else is Rust.

## Not done yet

Widgets, folders, icon packs, notification badges, gestures beyond swipe up/down, drag-to-rearrange.

MIT licensed.
