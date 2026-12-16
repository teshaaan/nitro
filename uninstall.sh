#!/usr/bin/env bash
# Removes what install.sh put in place. Stopping nitrod puts the fans back
# to automatic.
set -euo pipefail

sudo systemctl disable --now nitrod 2>/dev/null || true
sudo rm -f /etc/systemd/system/nitrod.service
sudo rm -f /usr/share/dbus-1/system.d/io.github.teshaaan.Nitro.conf
sudo rm -f /usr/local/bin/nitro /usr/local/bin/nitro-gui /usr/local/bin/nitrod
sudo systemctl daemon-reload
sudo systemctl reload dbus
rm -f "$HOME/.local/share/applications/nitrosense.desktop"
rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/nitrosense.svg"
if command -v omarchy >/dev/null && [[ -d $HOME/.config/omarchy/plugins/nitrosense.launcher ]]; then
    omarchy plugin remove nitrosense.launcher --yes || rm -rf "$HOME/.config/omarchy/plugins/nitrosense.launcher"
fi
echo "NitroSense is removed."
