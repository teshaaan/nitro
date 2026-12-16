#!/usr/bin/env bash
# Installs our patched acer-wmi driver with DKMS, so it loads at every boot
# and is rebuilt automatically when the kernel updates.
# Asks for your password (sudo). Undo with: ./uninstall-dkms.sh
set -euo pipefail
cd "$(dirname "$0")"

NAME=acer-wmi-nitro
VERSION=1.0
SRC=/usr/src/$NAME-$VERSION

if ! command -v dkms >/dev/null; then
    echo "DKMS isn't installed. Install it, then run this again:"
    echo "    sudo pacman -S --needed dkms"
    exit 1
fi

# The patched source for the running kernel is the bundled fallback.
./build.sh

echo "== Copying the driver source to $SRC"
sudo rm -rf "$SRC"
sudo install -Dm644 dkms/dkms.conf   "$SRC/dkms.conf"
sudo install -Dm755 dkms/prepare.sh  "$SRC/prepare.sh"
sudo install -Dm644 anv15-51.patch   "$SRC/anv15-51.patch"
sudo install -Dm644 Makefile         "$SRC/Makefile"
sudo install -Dm644 Kbuild           "$SRC/Kbuild"
sudo install -Dm644 build/acer-wmi.c "$SRC/acer-wmi.c"

echo "== Building and installing with DKMS"
sudo dkms remove "$NAME/$VERSION" --all 2>/dev/null || true
sudo dkms install "$NAME/$VERSION"

echo "== Removing predator_v4=1 (it hides our model's fan control)"
# Keep a copy of the old file, then write the new one.
if [[ -f /etc/modprobe.d/acer-wmi.conf ]]; then
    sudo cp /etc/modprobe.d/acer-wmi.conf /etc/modprobe.d/acer-wmi.conf.nitro-backup
    sudo rm /etc/modprobe.d/acer-wmi.conf
fi

echo
echo "Done. The patched driver loads from the next boot."
echo "To switch now without rebooting:  sudo modprobe -r acer_wmi && sudo modprobe acer_wmi"
echo "Check it with:  modinfo -n acer_wmi   (should say .../updates/dkms/...)"
