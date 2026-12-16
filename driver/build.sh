#!/usr/bin/env bash
# Downloads the official acer-wmi driver code for YOUR kernel version,
# adds the Nitro ANV15-51 fan control fix, and builds it.
set -euo pipefail
cd "$(dirname "$0")"

KREL=$(uname -r)
KDIR=/lib/modules/$KREL/build

# 1. Kernel headers are needed to build a driver.
if [[ ! -d $KDIR ]]; then
    pkg=$(pacman -Qoq "/usr/lib/modules/$KREL/vmlinuz" 2>/dev/null || echo linux)
    echo "Kernel headers are missing. Install them, then run this again:"
    echo "    sudo pacman -S --needed base-devel ${pkg}-headers"
    exit 1
fi

# 2. Work out the version tag, e.g. 6.12.4-1-arch -> v6.12.4
base=${KREL%%-*}
IFS=. read -r maj min pat _ <<<"$base"
if [[ -z ${pat:-} || $pat == 0 ]]; then tag="v$maj.$min"; else tag="v$maj.$min.$pat"; fi

# 3. Download the driver source from kernel.org.
rm -rf build && mkdir build
url="https://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git/plain/drivers/platform/x86/acer-wmi.c?h=$tag"
echo "Downloading acer-wmi.c for $tag ..."
curl -fsSL --proto =https --tlsv1.2 --max-time 60 "$url" -o build/acer-wmi.c

# 4. Apply our fix.
echo "Applying the ANV15-51 patch ..."
patch --forward build/acer-wmi.c < anv15-51.patch

# 5. Build.
cp Makefile Kbuild build/
echo "Building ..."
make -C build
cp build/acer-wmi.ko .
echo
echo "Done! Built: $(pwd)/acer-wmi.ko"
echo "Next: ./load.sh"
