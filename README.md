# FM1 Carnatic for Android tablets

The FM-1 Carnatic instrument as an app: 154 ragas, the concert, lessons and phrases, playable by touch. No FM-1, no emulator and no Internet needed.

**[Download the APK](https://github.com/cindulasai/fm1-carnatic-android-tablet/releases/latest)**, open it on the device and allow the install. Or build it yourself, below.

## Put it on a device

1. On the device: Settings, About, tap *Build number* seven times; then Developer options, *USB debugging* on.
2. Plug it in and allow this computer.
3. Run `./install.sh`

It tests, builds, signs, installs and checks what arrived. An update keeps the settings. `./install.sh --build` only makes the APK.

Needs JDK 17, the Android SDK with NDK 28.2, Rust with `cargo-ndk`, and the targets `aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`.

## Which devices

Android 8.0 and later, 64-bit and 32-bit ARM, and x86. The panel lays itself out for the screen it gets, from square tablets to long phones, in landscape. The same APK runs on phones and tablets: this repository and **fm1-carnatic-android-phone** hold the same app.

## Safe by design

- **One permission: vibrate.** Without the Internet permission Android itself keeps the app offline. It cannot see files, camera, microphone or location.
- **One way in: the launcher.** It takes no files, links or messages from other apps.
- **No network code at all.** No accounts, ads, analytics or trackers.
- **No outside code runs.** The instrument is compiled in; nothing is downloaded or loaded later.
- **Backups are treated as hostile.** `core/test/fuzz_test.c` feeds thousands of damaged and forged ones to the app's own reader under a sanitizer.
- **Nothing personal in this repository.** `tools/check-private.sh` runs before each commit and push and stops anything that looks private.

## Where the instrument comes from

`core/firmware` is a copy of **fm1-carnatic**, the source of truth. Never edit it here. After a change there:

    core/sync.sh            # copy the latest sources (fm1-carnatic must have been built once)
    core/test/run.sh        # about 45 s: ragas, controls, saves, hostile backups

## Licence

GPL-3.0-only (`LICENSE`); the instrument's parts in `core/LICENSING.md`. The app is based on fm1droid (c) criapix (`LICENSE-fm1droid.txt`) and draws the panel with code of fm1-emu (c) Joakim Eriksson and contributors (`LICENSE-fm1-emu.txt`), both MIT. Not affiliated with M-VAVE.
