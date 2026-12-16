#!/usr/bin/env bash
# Swaps the normal acer-wmi driver for our patched one.
# This is TEMPORARY: rebooting brings back the normal driver.
set -euo pipefail
cd "$(dirname "$0")"

[[ -f acer-wmi.ko ]] || { echo "acer-wmi.ko not found. Run ./build.sh first."; exit 1; }

# Remember what the normal driver needs, so we can load those first.
deps=$(modinfo -F depends acer_wmi | tr ',' ' ')

# If loading ours fails, put the normal driver back.
restore_stock() {
    echo "Something went wrong. Putting the normal driver back."
    sudo modprobe acer_wmi || true
}

echo "Unloading the normal driver ..."
sudo modprobe -r acer_wmi
if [[ -n $deps ]] && ! sudo modprobe -a $deps; then
    restore_stock
    exit 1
fi

echo "Loading our patched driver ..."
if ! sudo insmod ./acer-wmi.ko; then
    restore_stock
    sudo dmesg | tail -n 10
    exit 1
fi

# "O" in taint means an out-of-tree (self-built) driver is loaded, i.e. ours.
taint=$(cat /sys/module/acer_wmi/taint 2>/dev/null || true)
echo "Driver loaded (taint flags: '${taint}', 'O' means it's our build)."

for d in /sys/class/hwmon/hwmon*; do
    if [[ $(cat "$d/name") == acer ]]; then
        echo "Acer sensors at $d:"
        command ls -1 "$d" | grep -E '^(pwm|fan|temp)' | tr '\n' ' '
        echo
    fi
done
echo "If you see pwm1 and pwm2 above, run: ./test-fans.sh"
