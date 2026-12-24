#!/bin/sh
set -eu
cd "$(dirname "$0")"
rustc -C llvm-args=--enable-machine-outliner=always --edition=2021 -C opt-level=z -C lto -C codegen-units=1 -C panic=abort -C strip=symbols -C link-args="-Wl,-z,pack-relative-relocs,-T,compact.ld,--no-eh-frame-hdr,--build-id=none,-z,noseparate-code,-l:libX11.so.6,-l:libcairo.so.2,-l:libpangocairo-1.0.so.0,-l:libpango-1.0.so.0,-l:libglib-2.0.so.0,-l:libgobject-2.0.so.0,-lc" main.rs -o nitropad
strip --strip-section-headers nitropad
