# NitroSense for Linux

Performance modes, real fan control and a live system monitor for the
**Acer Nitro V15 (ANV15-51)** on Linux, made for
[Omarchy](https://omarchy.org/) (Arch + Hyprland). It works like Acer's
NitroSense app on Windows.

![The home page: CPU and GPU temperature dial, load charts, fan speeds, memory and battery](docs/home.webp)

## What it does

- **Performance modes**: Eco, Quiet, Balanced and Performance, with one click.
- **Fan control**: Auto (the laptop decides), Max, or Custom, with a separate
  speed for the CPU fan and the GPU fan.
- **Live monitoring**: CPU and GPU temperature, load and clock, both fans'
  speed, memory, swap, RAM and SSD temperature, the NVIDIA and Intel GPUs,
  and the battery's charge, power draw, health and charge cycles.
- **A bar icon**: the logo sits in the Omarchy bar. Click it to open the app.
- **A command**, `nitro`, for scripts and key binds.

| Modes and fans | Battery | Monitoring |
|---|---|---|
| ![Modes and fans page](docs/modes.webp) | ![Battery page](docs/battery.webp) | ![Monitoring page](docs/monitoring.webp) |

![The NitroSense logo in the Omarchy bar](docs/bar.webp)

## Install

You need Rust (`sudo pacman -S rust`) and the headers for your kernel
(`build.sh` tells you the exact package if they're missing).

```bash
git clone https://github.com/teshaaan/nitro.git
cd nitro

# 1. The fan control driver (rebuilt automatically on kernel updates)
sudo pacman -S --needed dkms
./driver/install-dkms.sh
sudo modprobe -r acer_wmi && sudo modprobe acer_wmi   # or reboot

# 2. The app, the service and the bar icon
./install.sh
```

Both scripts ask for your password and say what they're doing. Open
**NitroSense** from the app launcher (Super + Space) or click the logo in the
bar.

Why a driver? Linux's `acer-wmi` driver already knows how to control these
fans, but it doesn't switch that on for the ANV15-51 yet.
[`driver/`](driver/README.md) adds this model (about 15 lines) and builds the
official driver with it.

## Use

**In the app**: pick a mode at the bottom of the home page, or open
*Modes & fans* for fan control. Custom speeds go from 30% to 100%.

**From a terminal**:

```bash
nitro                    # print every reading
nitro mode quiet         # eco, quiet, balanced or performance
nitro fans auto          # the laptop controls the fans
nitro fans max           # both fans at full speed
nitro fans 60            # both fans at 60%
nitro fans 50 70         # CPU fan 50%, GPU fan 70%
```

## Safety

- **Never below 30%.** Lower custom speeds are refused.
- **Too hot? Back to Auto.** In Custom mode the laptop no longer speeds the
  fans up by itself, so if the CPU or GPU reaches 90 °C, the fans go back to
  Auto.
- **Auto when it stops.** The fans go back to Auto when the service starts,
  stops, crashes or is killed.
- Changes go through a small service, `nitrod`. It is the only part that runs
  as root and it is locked down by systemd: no network, no devices, no extra
  privileges. The app and the `nitro` command run as you. Anyone logged in to
  the laptop can change the mode and fans, as with power-profiles-daemon.

## How it works

```
NitroSense app ─┐                     ┌─ /sys/firmware/acpi/platform_profile  (modes)
                ├─ D-Bus ─ nitrod ────┤
nitro command ──┘   (runs as root)    └─ /sys/class/hwmon/…/pwm1, pwm2         (fans)
```

Readings come straight from `/sys` and `/proc`, and from `nvidia-smi` while the
NVIDIA GPU is awake. The app never wakes the NVIDIA GPU just to read it. It
uses about 30 MB of RAM and a few percent of one CPU core.

| Part | Where |
|---|---|
| Sensors, battery, CPU, GPU and memory readings | `src/` (the `nitro` library) |
| Window (Slint) | `src/bin/nitro-gui/`, `ui/` |
| Service | `src/bin/nitrod.rs`, `packaging/nitrod.service` |
| Bar icon (Omarchy shell plugin) | `packaging/omarchy-plugin/` |
| Driver patch and DKMS | `driver/` |

Build and test: `cargo build`, `cargo clippy --all-targets && cargo test`.

## Uninstall

```bash
./uninstall.sh            # the app, service and bar icon (fans go back to Auto)
./driver/uninstall-dkms.sh   # the driver, then reboot
```

## Notes

- Tested on the Acer Nitro V15 ANV15-51 with Linux 7.3. Other Acer
  Nitro/Predator laptops may work with a similar driver entry, but haven't
  been tested.
- "Performance" here is the firmware's `balanced-performance` profile. The
  firmware rejects the full `performance` profile on this model.
- There is no battery charge limit yet: the kernel driver doesn't offer one
  for this laptop.
- Not made by or affiliated with Acer. NitroSense is Acer's name for its
  Windows app. The logo here is this project's own.
- License: MIT (see `LICENSE`). The driver patch in `driver/` changes Linux
  kernel code, so it is GPL-2.0, like the kernel.
- Font: [Chakra Petch](https://fonts.google.com/specimen/Chakra+Petch),
  SIL Open Font License (`ui/fonts/OFL.txt`).
