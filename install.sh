#!/usr/bin/env bash
# Builds NitroSense and installs it:
#   /usr/local/bin/nitro, nitro-gui, nitrod     the programs
#   /usr/share/dbus-1/system.d/...              who may talk to nitrod
#   /etc/systemd/system/nitrod.service          starts nitrod at boot
#   ~/.local/share/applications + icons         the app launcher entry
#   ~/.config/omarchy/plugins/nitrosense.launcher   the logo in the Omarchy bar
#
# It asks for your password (sudo) for the system parts.
set -euo pipefail
cd "$(dirname "$0")"

echo "== Building (release)"
cargo build --release --bins

echo "== Installing the programs"
sudo install -Dm755 target/release/nitro     /usr/local/bin/nitro
sudo install -Dm755 target/release/nitro-gui /usr/local/bin/nitro-gui
sudo install -Dm755 target/release/nitrod    /usr/local/bin/nitrod

echo "== Installing the service"
sudo install -Dm644 packaging/io.github.teshaaan.Nitro.conf /usr/share/dbus-1/system.d/io.github.teshaaan.Nitro.conf
sudo install -Dm644 packaging/nitrod.service /etc/systemd/system/nitrod.service
sudo systemctl daemon-reload
# D-Bus needs to re-read its rules before nitrod can take its name.
sudo systemctl reload dbus
sudo systemctl enable nitrod
sudo systemctl restart nitrod

echo "== Adding NitroSense to the app launcher"
install -Dm644 packaging/nitrosense.desktop "$HOME/.local/share/applications/nitrosense.desktop"
install -Dm644 ui/logo-small.svg "$HOME/.local/share/icons/hicolor/scalable/apps/nitrosense.svg"

# On Omarchy: put the NitroSense logo on the right of the bar (click opens the app).
if command -v omarchy >/dev/null; then
    echo "== Adding the NitroSense logo to the Omarchy bar"
    plugin="$HOME/.config/omarchy/plugins/nitrosense.launcher"
    rm -rf "$plugin"
    mkdir -p "$plugin"
    cp -r packaging/omarchy-plugin/. "$plugin/"
    omarchy plugin enable nitrosense.launcher --after omarchy.tray 2>/dev/null \
        || omarchy plugin enable nitrosense.launcher || true
fi

echo
systemctl --no-pager --lines=3 status nitrod || true
echo
echo "Done. Open NitroSense from the app launcher, or run: nitro-gui"
echo "Try the command line too: nitro mode quiet"
