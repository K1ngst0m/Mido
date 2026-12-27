#!/usr/bin/env bash
# Ubuntu runners need the same SDL headers as the portable build.
set -euo pipefail
scripts=$(dirname "$(realpath "$0")")
sudo apt-get update -qq
xargs sudo apt-get install -y --no-install-recommends < "$scripts/linux-packages.txt"
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_OPT_LEVEL=1
if [[ $(uname -m) == aarch64 && -x engine/scripts/build-linux-arm64.sh && -x scripts/build-linux-arm64.sh ]]; then
    target=aarch64-unknown-linux-gnu
    "$scripts/test.sh" --release --target "$target"
    ./scripts/build-linux-arm64.sh
    game=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["name"])')
    python3 scripts/package.py linux "target/$target/release/$game" --arm64
else
    "$scripts/test.sh" --release
fi
