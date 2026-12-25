#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Test, build, sign and install the app on the Android device that is plugged in, and check what arrived.   ./install.sh
# --build: stop once the APK is ready. --install: only install the APK that is ready. ANDROID_SERIAL picks one of
# several devices. Signed with this Mac's own key (~/.android, never in this folder): the same key
# each time, so an update keeps the settings. FM1_KEYSTORE, FM1_KEYPASS and FM1_KEYALIAS name another.
set -eu
cd "$(dirname "$0")"
stop() { printf '\nNot installed: %s\n' "$1" >&2; exit 1; }
export ANDROID_HOME="${ANDROID_HOME:-/opt/homebrew/share/android-commandlinetools}"
[ -n "${JAVA_HOME:-}" ] || export JAVA_HOME="$(brew --prefix openjdk@17)/libexec/openjdk.jdk/Contents/Home"
export PATH="$HOME/.cargo/bin:$ANDROID_HOME/platform-tools:$PATH"
BT="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
ID=com.fm1carnatic.nativeapp
mkdir -p build

V="$(sed -n 's/.*versionName = "\(.*\)".*/\1/p' app/build.gradle.kts)"; OUT="build/FM1-Carnatic-$V.apk"
if [ "${1:-}" != --install ]; then
(cd native/fm1droid && cargo test --release --locked) > build/engine.log 2>&1 & E=$!
./gradlew :app:testDebugUnitTest :app:assembleRelease :app:lintRelease --parallel > build/app.log 2>&1 & A=$!
wait $E || { tail -30 build/engine.log >&2; wait $A || true; stop "the engine's tests failed."; }
wait $A || { grep -E "^e:|FAILED|went wrong" -A4 build/app.log | head -40 >&2; stop "the app's tests or build failed."; }

rm -f build/FM1-Carnatic-*.apk
"$BT/zipalign" -P 16 -f 4 app/build/outputs/apk/release/app-release-unsigned.apk build/aligned.apk
export FM1_KEYPASS="${FM1_KEYPASS:-android}"
"$BT/apksigner" sign --ks "${FM1_KEYSTORE:-$HOME/.android/debug.keystore}" --ks-pass env:FM1_KEYPASS ${FM1_KEYALIAS:+--ks-key-alias "$FM1_KEYALIAS"} --out "$OUT" build/aligned.apk
"$BT/apksigner" verify "$OUT" || stop "the signature is not right."
"$BT/zipalign" -c -P 16 4 "$OUT"
# nothing may slip in with a library: one harmless permission, one way in, no trace of the Mac it was built on
GOT="$("$BT/aapt2" dump badging "$OUT" | grep "^uses-permission" | grep -v DYNAMIC_RECEIVER_NOT_EXPORTED)"
[ "$GOT" = "uses-permission: name='android.permission.VIBRATE'" ] || stop "the app asks for more than it should: $GOT"
[ "$("$BT/aapt2" dump xmltree "$OUT" --file AndroidManifest.xml | grep -c 'exported.*=true')" = 1 ] || stop "more than the launcher could open the app."
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT; unzip -q "$OUT" -d "$T"
if grep -rlaF "$HOME" "$T" >&2; then stop "the app holds a path of this Mac."; fi
fi
[ -f "$OUT" ] || stop "$OUT is not built yet: run ./install.sh"
SUM="$(shasum -a 256 "$OUT" | cut -d' ' -f1)"
echo "Ready: $OUT ($V, sha256 $SUM)"
[ "${1:-}" != --build ] || exit 0

N="$(adb devices | grep -c 'device$' || true)"; [ -z "${ANDROID_SERIAL:-}" ] || N=1
[ "$N" != 0 ] || stop "no Android device found. Plug it in, turn on USB debugging (Settings > About > tap Build number seven times > Developer options) and allow this Mac."
[ "$N" = 1 ] || stop "more than one device is plugged in. Leave only the one you want."
adb install -r "$OUT" || stop "the device refused it. If it says the signatures differ, the app there was signed on another Mac."
THERE="$(adb shell sha256sum "$(adb shell pm path $ID | head -1 | sed 's/package://' | tr -d '\r')" | cut -d' ' -f1)"
[ "$THERE" = "$SUM" ] || stop "what is on the device is not what was built."
echo "Installed and checked: FM-1 Carnatic $V. Its settings are kept."
