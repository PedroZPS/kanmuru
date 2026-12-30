#!/bin/sh
# Lo que tiene que pasar antes de dar algo por terminado. Es lo mismo que ejecuta
# GitHub en Linux y macOS.
set -eu
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
