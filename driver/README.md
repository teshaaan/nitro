# Fan control driver fix for the Acer Nitro ANV15-51

Linux's `acer-wmi` driver already knows how to control the fans on many Acer
gaming laptops, but only turns it on for models it has a list entry for. The
Nitro ANV15-51 isn't on that list yet.

`anv15-51.patch` adds it (about 15 lines). The scripts build the official
driver code for your running kernel with that patch applied.

## Usage

```bash
sudo pacman -S --needed base-devel linux-headers   # build.sh tells you the exact headers package
./build.sh       # download the driver code, patch it, build acer-wmi.ko
./load.sh        # swap in our driver (until next reboot)
./test-fans.sh   # guided fan test, always returns fans to automatic
```

To go back to the normal driver: reboot.

## Make it permanent (DKMS)

```bash
sudo pacman -S --needed dkms
./install-dkms.sh     # builds, installs, removes the predator_v4 option
```

DKMS rebuilds the driver whenever the kernel updates. Before each build,
`dkms/prepare.sh` downloads the stock acer-wmi.c for the new kernel and
applies the patch. If that fails, it uses the copy bundled at install time.

`predator_v4=1` has to go: with it set, the driver uses a generic profile
without fan control and ignores our model entry.

To undo: `./uninstall-dkms.sh`, then reboot.

## What the fan files mean

In the `acer` folder under `/sys/class/hwmon/`:

| File | Meaning |
|---|---|
| `pwm1_enable`, `pwm2_enable` | `2` = automatic, `1` = custom speed, `0` = max |
| `pwm1`, `pwm2` | Custom speed, `0`–`255` (255 = 100%) |
| `fan1_input`, `fan2_input` | Current fan speed in RPM |
