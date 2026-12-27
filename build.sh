#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --locked --release
cp target/x86_64-unknown-linux-gnu/release/nitropad ./nitropad
