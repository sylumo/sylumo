#!/usr/bin/env bash
# Builds the iOS Simulator binary. Requires macOS, Xcode, and the ios-sim Rust target.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
APP="$(cd "$ROOT/.." && pwd)"
TARGET="${TARGET:-aarch64-apple-ios-sim}"
if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "iOS packaging needs macOS + Xcode. On Linux, run:" >&2
  echo "  cargo check --manifest-path \"$APP/Cargo.toml\" --lib --target aarch64-apple-ios-sim" >&2
  exit 1
fi
cargo build --manifest-path "$APP/Cargo.toml" --lib --release --target "$TARGET"
xcodebuild -project "$ROOT/mobile_hello.xcodeproj" -scheme mobile_hello -sdk iphonesimulator -configuration Debug build
