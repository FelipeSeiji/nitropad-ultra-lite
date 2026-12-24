#!/bin/sh
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/scalable/apps"
cfg="$HOME/.config/nitropad"
mkdir -p "$bin" "$apps" "$icons" "$cfg"
install -m755 nitropad "$bin/nitropad"
install -m644 nitropad.svg "$icons/nitropad.svg"
if [ ! -e "$cfg/nitropad.conf" ]; then install -m600 nitropad.conf "$cfg/nitropad.conf"; fi
cat >"$apps/nitropad.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=NitroPad Ultra Lite
GenericName=Editor de texto
Comment=Editar arquivos de texto com baixo consumo de memória
Exec="$bin/nitropad" %f
Icon=nitropad
Terminal=false
Categories=Utility;TextEditor;
MimeType=text/plain;
StartupNotify=false
DESKTOP
