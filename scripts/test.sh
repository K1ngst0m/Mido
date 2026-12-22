#!/usr/bin/env bash
# Run from the engine root or either game root.
set -euo pipefail
export CMAKE="$(realpath "$(dirname "$0")/cmake-sdl")"
exec cargo test --locked --features bundled-sdl "$@"
