# Store packaging

Sylumo can produce the binaries a store listing needs. Uploading a listing, filling a privacy card, and submitting Play Console or App Store Connect still need a developer account. Those console steps are not run from this Linux checkout.

## Android

Debug packaging:

```bash
bash examples/demo/android/build.sh
```

`ABI` may be `x86_64`, `arm64-v8a`, `armeabi-v7a`, or `all`. A store upload should use a release keystore, `android:debuggable="false"`, and one APK that contains every ABI you ship.

```bash
RELEASE=1 \
KEYSTORE_RELEASE=/path/to/release.keystore \
KEY_ALIAS=upload \
KEYSTORE_PASS=... \
KEY_PASS=... \
ABI=all \
bash examples/demo/android/build.sh
```

`versionCode` and `versionName` live in `android/AndroidManifest.xml`.

Play Console then takes the signed APK or an App Bundle built from the same `.so` files. Privacy text, screenshots, and content rating stay in the console.

## iOS

A Linux host can `cargo check` the iOS targets. Archiving and uploading need a Mac with Xcode, an Apple Developer account, and a provisioning profile.

1. On the Mac, follow [`examples/demo/ios/README.md`](../examples/demo/ios/README.md) and confirm a live Simulator or device frame.
2. In Xcode, set the team, bundle id, and version.
3. Product -> Archive, then distribute to App Store Connect.
4. Complete the App Store privacy answers and screenshots in App Store Connect.

The Simulator was not launched on this Linux workspace. `cargo check` is not a live frame and is not a store upload.
