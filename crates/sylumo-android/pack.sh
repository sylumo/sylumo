#!/usr/bin/env bash
# Packs a Sylumo Android app. The app keeps android/AndroidManifest.xml and a thin build.sh.
# Usage: pack.sh <app-android-dir>
set -euo pipefail
ANDROID_DIR="$(cd "$1" && pwd)"
APP="$(cd "$ANDROID_DIR/.." && pwd)"
CRATE="$(cd "$(dirname "$0")" && pwd)"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [[ -z "$SDK" ]]; then
  echo "set ANDROID_HOME or ANDROID_SDK_ROOT" >&2
  exit 1
fi
NDK="${ANDROID_NDK:-$SDK/ndk/29.0.14033849}"
ABI="${ABI:-x86_64}"
API=26
BUILD_TOOLS="$SDK/build-tools/36.0.0"
PLATFORM="$SDK/platforms/android-34/android.jar"
OUT="$ANDROID_DIR/build"
TARGET_DIR="${CARGO_TARGET_DIR:-$(cargo metadata --manifest-path "$APP/Cargo.toml" --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')}"
RELEASE="${RELEASE:-0}"
FREETYPE_CALLER="${SYLUMO_FREETYPE_ANDROID:-}"
LIB="$(python3 - "$ANDROID_DIR/AndroidManifest.xml" <<'PY'
import sys
import xml.etree.ElementTree as ET
ns = {"android": "http://schemas.android.com/apk/res/android"}
root = ET.parse(sys.argv[1]).getroot()
for meta in root.findall(".//meta-data"):
    if meta.get("{http://schemas.android.com/apk/res/android}name") == "android.app.lib_name":
        print(meta.get("{http://schemas.android.com/apk/res/android}value") or "")
        break
PY
)"
if [[ -z "$LIB" ]]; then
  echo "AndroidManifest.xml needs android.app.lib_name" >&2
  exit 1
fi

abi_target() {
  case "$1" in
    x86_64) echo x86_64-linux-android ;;
    arm64-v8a) echo aarch64-linux-android ;;
    armeabi-v7a) echo armv7-linux-androideabi ;;
    *) echo "unsupported ABI $1" >&2; exit 1 ;;
  esac
}

abi_clang() {
  case "$1" in
    x86_64) echo "x86_64-linux-android${API}-clang" ;;
    arm64-v8a) echo "aarch64-linux-android${API}-clang" ;;
    armeabi-v7a) echo "armv7a-linux-androideabi${API}-clang" ;;
  esac
}

export PATH="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin:$SDK/platform-tools:$PATH"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android${API}-clang"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android${API}-clang"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/$(abi_clang armeabi-v7a)"

if [[ "$ABI" == "all" ]]; then
  ABIS=(x86_64 arm64-v8a armeabi-v7a)
else
  abi_target "$ABI" >/dev/null
  ABIS=("$ABI")
fi

rm -rf "$OUT"
mkdir -p "$OUT/classes" "$OUT/apk"
for one in "${ABIS[@]}"; do
  TARGET="$(abi_target "$one")"
  if [[ -n "$FREETYPE_CALLER" ]]; then
    export SYLUMO_FREETYPE_ANDROID="$FREETYPE_CALLER"
  elif [[ -f /tmp/sylumo-freetype/android-${one}/lib/libfreetype.a ]]; then
    export SYLUMO_FREETYPE_ANDROID="/tmp/sylumo-freetype/android-${one}/lib"
  else
    unset SYLUMO_FREETYPE_ANDROID
  fi
  cargo build --manifest-path "$APP/Cargo.toml" --lib --target "$TARGET" --release
  mkdir -p "$OUT/lib/$one"
  cp "$TARGET_DIR/$TARGET/release/lib${LIB}.so" "$OUT/lib/$one/" 2>/dev/null \
    || cp "$APP/target/$TARGET/release/lib${LIB}.so" "$OUT/lib/$one/" \
    || cp "$(find "$APP" -path "*${TARGET}/release/lib${LIB}.so" | head -1)" "$OUT/lib/$one/"
done

MANIFEST="$ANDROID_DIR/AndroidManifest.xml"
APK_NAME="${LIB}-debug.apk"
KEYSTORE="$ANDROID_DIR/debug.keystore"
KEY_ALIAS="${KEY_ALIAS:-androiddebugkey}"
KEYSTORE_PASS="${KEYSTORE_PASS:-android}"
KEY_PASS="${KEY_PASS:-android}"
if [[ "$RELEASE" == "1" ]]; then
  MANIFEST="$OUT/AndroidManifest.xml"
  sed 's/android:debuggable="true"/android:debuggable="false"/' "$ANDROID_DIR/AndroidManifest.xml" > "$MANIFEST"
  APK_NAME="${LIB}-release.apk"
  KEYSTORE="${KEYSTORE_RELEASE:-}"
  if [[ -z "$KEYSTORE" || ! -f "$KEYSTORE" ]]; then
    echo "set KEYSTORE_RELEASE to a release keystore" >&2
    exit 1
  fi
fi

javac --release 8 -classpath "$PLATFORM" -d "$OUT/classes" \
  "$CRATE/java/dev/sylumo/"*.java
"$BUILD_TOOLS/d8" --min-api "$API" --output "$OUT" $(find "$OUT/classes" -name '*.class')

"$BUILD_TOOLS/aapt" package -f -M "$MANIFEST" -I "$PLATFORM" -F "$OUT/apk/unaligned.apk" "$OUT"
(
  cd "$OUT"
  zip -q -r apk/unaligned.apk classes.dex lib
)
"$BUILD_TOOLS/zipalign" -f 4 "$OUT/apk/unaligned.apk" "$OUT/apk/${LIB}.apk"

if [[ "$RELEASE" != "1" && ! -f "$KEYSTORE" ]]; then
  keytool -genkeypair -keystore "$KEYSTORE" -storepass android -keypass android \
    -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Sylumo Debug,O=Sylumo,C=US" >/dev/null
fi
"$BUILD_TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-pass "pass:$KEYSTORE_PASS" --ks-key-alias "$KEY_ALIAS" --key-pass "pass:$KEY_PASS" \
  --out "$OUT/apk/$APK_NAME" "$OUT/apk/${LIB}.apk"
echo "$OUT/apk/$APK_NAME"
