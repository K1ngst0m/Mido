#!/usr/bin/env bash
# Called from either game root. Cross builds use Debian/Ubuntu multiarch.
set -euo pipefail
target=aarch64-unknown-linux-gnu
if [[ $(rustc -vV | sed -n 's/^host: //p') != "$target" ]]; then
    for tool in aarch64-linux-gnu-gcc aarch64-linux-gnu-g++; do
        command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
    done
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
    export PKG_CONFIG_ALLOW_CROSS=1
    export PKG_CONFIG_PATH=
    export PKG_CONFIG_LIBDIR=/usr/lib/aarch64-linux-gnu/pkgconfig:/usr/share/pkgconfig
fi
CMAKE="$(dirname "$(realpath "$0")")/cmake-sdl"
export CMAKE
exec cargo build --locked --release --target "$target" --features bundled-sdl "$@"
