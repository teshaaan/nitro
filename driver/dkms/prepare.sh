#!/usr/bin/env bash
# DKMS runs this before each build, with the kernel version it builds for.
# It downloads the stock acer-wmi.c for that kernel and adds our patch, so
# the driver matches the kernel. If that fails (offline, or the code moved
# so the patch doesn't fit), the bundled acer-wmi.c is used instead.
set -uo pipefail
cd "$(dirname "$0")"

kernelver=${1:?kernel version}
base=${kernelver%%-*}
IFS=. read -r maj min pat _ <<<"$base"
if [[ -z ${pat:-} || $pat == 0 ]]; then tag="v$maj.$min"; else tag="v$maj.$min.$pat"; fi
url="https://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git/plain/drivers/platform/x86/acer-wmi.c?h=$tag"

if curl -fsSL --proto =https --tlsv1.2 --max-time 30 --max-filesize 2000000 "$url" -o fresh.c && patch --forward --silent fresh.c < anv15-51.patch; then
    mv fresh.c acer-wmi.c
    echo "acer-wmi-nitro: using acer-wmi.c from $tag"
else
    rm -f fresh.c fresh.c.orig fresh.c.rej
    echo "acer-wmi-nitro: couldn't get acer-wmi.c for $tag, using the bundled copy"
fi
