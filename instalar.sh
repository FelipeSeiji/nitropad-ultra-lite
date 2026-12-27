#!/bin/sh
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
data="$HOME/.local/share"
install -Dm755 nitropad "$bin/nitropad-rust"
install -Dm644 nitropad.svg "$data/icons/hicolor/scalable/apps/nitropad-rust.svg"
mkdir -p "$data/applications"
cat > "$data/applications/nitropad-rust.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=NitroPad Rust
Exec="$bin/nitropad-rust" %f
Icon=nitropad-rust
Terminal=false
Categories=Utility;TextEditor;
MimeType=text/plain;
DESKTOP
