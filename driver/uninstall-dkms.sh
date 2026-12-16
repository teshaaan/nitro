#!/usr/bin/env bash
# Removes the DKMS driver and puts the old modprobe option back.
# After a reboot the stock acer-wmi driver is used again.
set -euo pipefail

sudo dkms remove acer-wmi-nitro/1.0 --all || true
sudo rm -rf /usr/src/acer-wmi-nitro-1.0
if [[ -f /etc/modprobe.d/acer-wmi.conf.nitro-backup ]]; then
    sudo mv /etc/modprobe.d/acer-wmi.conf.nitro-backup /etc/modprobe.d/acer-wmi.conf
fi
echo "The patched driver is removed. Reboot to use the stock driver."
