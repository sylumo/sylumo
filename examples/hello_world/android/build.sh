#!/usr/bin/env bash
# Packs the hello_world APK with the shared sylumo-android Java bridge.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
APP="$(cd "$ROOT/.." && pwd)"
CRATE="$(
  cargo metadata --manifest-path "$APP/Cargo.toml" --format-version 1 \
    --filter-platform aarch64-linux-android \
    | python3 -c 'import json,sys
from pathlib import Path
for pkg in json.load(sys.stdin)["packages"]:
    if pkg["name"] == "sylumo-android":
        print(Path(pkg["manifest_path"]).resolve().parent)
        raise SystemExit(0)
raise SystemExit("cannot find sylumo-android in cargo metadata")'
)"
exec bash "$CRATE/pack.sh" "$ROOT"
