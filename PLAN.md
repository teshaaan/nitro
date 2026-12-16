# Nitro: project plan and handoff

This file sums up the planning session where this project started, so work
can continue in Claude Code. Hardware facts and safety rules are in CLAUDE.md.

## Goal

An open source, NitroSense-style app for the Acer Nitro V15 (ANV15-51) on
Omarchy, published on GitHub. It should be impressive, not just a basic tool:

- Performance modes
- Real fan control: Auto / Max / Custom, and later fan curves
- Live CPU/GPU temperatures and fan speeds
- A Waybar top-bar button with a quick panel (mode buttons, fan slider)
- A main window in NitroSense black and red
- Written in Rust (I'm learning Rust through this project)

## Decisions made

- **Language:** Rust.
- **GUI library:** Slint (decided 2026-12-16). The UI goes in `.slint` files,
  the logic in Rust.
- **Colours:** NitroSense black and red only. It doesn't follow the Omarchy
  theme.
- **Logo:** our own angular "N", not Acer's Nitro logo (that's Acer's
  trademark, and the repo is public).
- **Mode names in the UI:** Eco = low-power, Quiet = quiet,
  Balanced = balanced, Performance = balanced-performance.
- **Fan modes:** Auto / Max / Custom (separate CPU and GPU sliders,
  30–100%), fan curves later.
- **Order:** build a GUI mockup with fake data first (it never touches /sys),
  then DKMS, `nitro-core`, `nitrod`, and wire the GUI to them. The GUI never
  writes to /sys itself; it asks `nitrod`, so the fans can go back to auto
  even if the GUI crashes.
- **Hardware access:** use the kernel's own `acer_wmi` driver, not Linuwu-Sense.
- **Fan control:** the "impressive option". Patch `acer_wmi` to switch fan
  control on for the ANV15-51, test it, and report the result upstream.
- **Hide "performance" mode:** the firmware rejects it.

## What we found (kernel 7.3)

1. With the stock driver and no options, there were no modes and no Acer sensors.
2. With `predator_v4=1`, modes and sensors work. This is now permanent via
   `/etc/modprobe.d/acer-wmi.conf`.
3. Mode switching works for low-power, quiet, balanced and
   balanced-performance. Writing "performance" gives an I/O error.
4. There are no `pwm` files, so fan control is off for this model in the
   stock driver.
5. Why: the driver has fan control code (merged upstream in Oct 2025), but
   it only turns it on for models in its quirk list, and the ANV15-51
   isn't there. An upstream patch for this model was posted in July 2026
   (by Justin Vargas, reviewed by Armin Wolf). Its fan control part was
   never confirmed on real hardware, so nobody knows yet whether it works.

## The driver fix (in driver/)

- `anv15-51.patch` adds a quirk entry
  (`cpu_fans=1, gpu_fans=1, predator_v4=1, pwm=1`) and a DMI match for
  "Nitro ANV15-51". It applies cleanly to v7.3 and compiles.
- `build.sh` downloads `acer-wmi.c` for the running kernel from kernel.org,
  patches it and builds `acer-wmi.ko`. It needs `base-devel` and the
  kernel headers (the script prints the exact package name).
- `load.sh` swaps out the stock module and loads ours with `insmod`. This
  only lasts until reboot. Taint "O" means our build is the one loaded.
- `test-fans.sh` runs a guided test (max, 50%, 30%, then one fan fast and
  one slow) and always puts the fans back to auto.
- How the driver's fan files work:
  - `pwmN_enable`: 0 = max (turbo), 1 = custom, 2 = auto
  - `pwmN`: 0–255, which maps to 0–100%
  - channel 1 = CPU fan, channel 2 = GPU fan
- **Watch out:** passing `predator_v4=1` makes the driver use a generic
  quirk *without* pwm. It overrides our DMI entry. So before installing our
  driver permanently, remove the option from `/etc/modprobe.d/acer-wmi.conf`.

## Roadmap

### GUI (in progress, 2026-12-16)
- [x] Mockup with fake data (first version, replaced).
- [x] NitroSense-style redesign with **real readings**, updated every
      second on a background thread.
- [x] Second redesign (the first looked too plain). The look now:
  - A tachometer dial in the middle of Home: outer ring = CPU temp, inner
    ring = GPU temp, radial LED segments, and a red glow that gets
    stronger as the CPU heats up.
  - One heat scale for all heat and load: amber `#ffb000` -> orange
    `#ff6a00` -> nitro red `#ff1a3c`, on true black with carbon fibre.
  - Font: Chakra Petch (SIL OFL, cut corners like the logo). Big numbers
    are bold italic, leaning forward like a speedometer.
  - Slanted buttons and tabs, few boxes.
- [x] Third pass (2026-12-16): the second still felt plain and too crisp.
  - New logo: the user's two-piece "N", traced into `ui/logo.svg` with a
    chrome finish and a soft red glow (blur filter). `ui/logo-small.svg` is
    the same shape without the glow, for the window icon and top bar.
  - Smooth glowing arcs (`Gauge`) and bars (`Meter`) replace the LED
    segments: each has a soft bloom (the shape drawn again wider and
    fainter), a glossy highlight and a hot tip.
  - Chrome gradient on titles and white numbers; heat numbers are shiny
    (lighter on top). Selected buttons and tabs glow, with a glossy top.
  - Battery page: a glass battery capsule with a glowing charge.
  Four tabs:
  - **Home:** GPU clock ring, GPU/CPU usage charts, logo and current mode,
    temperature rings (GPU, CPU, system), sidebar with status, monitoring
    tiles and battery.
  - **Modes & Fans:** the four mode cards, fan RPM rings, Auto/Max/Custom
    and two sliders (30% minimum).
  - **Battery:** charge, power, time left, health, cycles, capacity, and
    battery modes (shown, but not usable yet, see below).
  - **Monitoring:** CPU, memory (with RAM and SSD temps), NVIDIA and Intel GPUs.
- [x] Mode and fan buttons only print and show a message. Changing
      anything needs `nitrod` (Phase 3).
- [ ] You try it (`cargo run --bin nitro-gui`) and we adjust the design.
- UI files: `ui/app.slint` (window and tabs), `ui/pages/*.slint`,
  `ui/widgets.slint`, `ui/theme.slint`, `ui/data.slint` (what Rust sends).
  Rust: `src/bin/nitro-gui/main.rs` (thread and buttons) and `view.rs`
  (reading → window).
- Check the design without opening a window:
  `NITRO_SCREENSHOT=shot.png NITRO_SCREENSHOT_PAGE=0 cargo run --bin nitro-gui`
  (pages 0-3).
- Icons use "JetBrainsMono Nerd Font" (on Omarchy by default).

#### What the laptop exposes (found 2026-12-16, all readable without root)
- Battery `BAT1` reports charge (µAh) and current, not energy. 386 cycles,
  holds 3124 of 3733 mAh (84% health). Charger is `ACAD`.
- **No charge limit:** there's no `charge_control_end_threshold` and no
  acer battery driver loaded. NitroSense's "Health mode (80%)" needs one.
  Look at whether acer-wmi can do it (like the fan fix), or the
  out-of-tree `acer-wmi-battery` module.
- Intel UHD (i915, `/sys/class/drm/cardN`, found by vendor `0x8086`):
  `gt_cur_freq_mhz` for the clock (`gt_act_freq_mhz` reads 0 when idle), and
  "busy %" from `gt/gt0/rc6_residency_ms` (time spent asleep).
- NVIDIA RTX 2050: `nvidia-smi` gives load, clock, VRAM, power and pstate.
  It's usually **asleep** (`power/runtime_status` = suspended), and
  running nvidia-smi then would wake it, so we only ask when it's already
  awake. To check: does asking every second keep it from going back to
  sleep? If so, ask less often.
- The Acer GPU temp (`temp2`) reads 0 while the NVIDIA GPU is asleep; shown
  as "OFF".
- RAM temp: hwmon `spd5118`. SSD temp: hwmon `nvme`.

### Phase 0: confirm fan control
- [x] Run driver/build.sh, load.sh and test-fans.sh, and record the results.
      **Fan control works** (2026-12-16, kernel 7.3). See
      "Phase 0 results" below.
- [x] Make it permanent with DKMS: `driver/install-dkms.sh` (written
      2026-12-16). On each kernel update `prepare.sh` downloads that kernel's
      acer-wmi.c and patches it, or falls back to the bundled copy. It also
      removes the `predator_v4` option (backed up as
      `acer-wmi.conf.nitro-backup`).
- [x] You ran `driver/install-dkms.sh`: the DKMS driver loads and fan control
      works (2026-12-16, after fixing the build with a `Kbuild` file).
- [ ] Check that it survives a reboot.
- [ ] Reply in the upstream thread with the test results
      (a real kernel contribution, which would be good for the README).
- [x] ~~If it doesn't work: fall back to modes-only~~ (not needed).

#### Phase 0 results (2026-12-16)
- The build was clean, the DMI name matched (`Acer` / `Nitro ANV15-51`),
  and `insmod` loaded it (taint `OE`: an out-of-tree build). `pwm1`, `pwm1_enable`, `pwm2`
  and `pwm2_enable` all appeared. dmesg showed no errors.
- Fan test (RPM, fan 1 / fan 2):

  | Setting | Fan 1 | Fan 2 | pwm read back |
  |---|---|---|---|
  | Auto (idle, ~54°C) | 2702 | 2579 | 0 / 0 |
  | Max (`enable=0`) | 7898 | 7384 | 0 / 0 |
  | Custom 50% (wrote 128) | 4391 | 4211 | 127 / 127 |
  | Custom 30% (wrote 77) | 2750 | 2632 | 76 / 76 |
  | Fan 1 100%, fan 2 30% | 7869 | 2658 | 255 / 76 |

- Each fan can be set on its own. Fans go back to auto
  (`pwmN_enable=2`) when asked.
- **Fan 1 is on the right side of the laptop** (it was louder at 100%).
- `pwm` reads back rounded down by the driver (77 → 76, 128 → 127),
  because the firmware works in whole percent. So the app should think in
  percent (minimum 30%) and convert to pwm, not compare raw pwm values
  with 77.
- In auto and max mode, `pwm` reads `0`, so it doesn't show the real speed.
  Use `fanN_input` (RPM) for that.
- 30% custom is about the same RPM as auto at idle, so 30% is a safe floor.
- `power-profiles-daemon` is running. It also writes `platform_profile`,
  so this still needs a decision (see "Still to decide").

### Phase 1: `nitro-core` (Rust library, in `src/lib.rs` for now)
- [x] Find the "acer" hwmon folder by name.
- [x] Read temps and fans into a `Status` struct (plus CPU, RAM, battery,
      Intel and NVIDIA GPUs, through `Sampler`). 13 unit tests.
- [x] Read and set the platform profile, with a `Mode` enum
      ("performance" is hidden: the firmware rejects it).
- [x] Fan control in `src/control.rs`: auto, max, or a custom % (never
      below 30%; percent rounds up so the driver reads back the same %).
      If setting the fans fails half-way, they go back to auto.
- [x] Clear error types. Unit tests that use a fake sysfs folder.

### Phase 2: `nitro` CLI
- [x] `nitro` (all readings), `nitro mode <name>`, `nitro fans auto|max|<cpu> [gpu]`.
      Plain argument matching, no `clap` needed yet.
- [ ] `nitro mode next` (for a Hyprland key bind).
- [ ] `nitro waybar`, which prints JSON for a Waybar custom module.
- Suggested crate: `clap`.

### Phase 3: `nitrod` background service (runs as root)
- [x] The only program that writes to /sys. The CLI and GUI ask it over D-Bus
      (`zbus` 6, name `io.github.teshaaan.Nitro`), so the user doesn't need
      sudo. Anyone logged in may use it, like power-profiles-daemon.
- [ ] A fan curve engine: read temps every 1–2 s and set the speed from a curve.
- [x] Safety: fans go back to auto when nitrod starts and stops, on SIGTERM
      and Ctrl+C, on a panic, and (ExecStopPost) after any crash.
- [x] systemd service, D-Bus policy and `install.sh` / `uninstall.sh`.
- [x] Locked-down service (no capabilities, devices or network) tested:
      modes and fans still work (2026-12-16).
- [x] Installed with `./install.sh`. Modes and fans work from the app and
      the `nitro` command (2026-12-16).
- [ ] A config file (`/etc/nitro/config.toml`) for saved curves and the default mode.

### Phase 4: Waybar button and quick panel
- [ ] A Waybar `custom/nitro` module: icon + CPU temp. Left click opens the
      panel, right click runs `nitro mode next`.
- [ ] A popup quick panel under the bar (layer-shell), with mode buttons and
      a fan slider.
- [ ] Use Omarchy theme colors.

### Phase 5: main window
- [ ] A dashboard with temps and fans, mode cards, and fan control.
- [ ] A fan curve editor with draggable points.
- [ ] Open it with the NitroSense key (Hyprland bind).

### Phase 6: publish
- [ ] README with screenshots and a GIF, install script, license (GPL-2.0 for
      the driver patch, matching the kernel; app license still to decide),
      and a later AUR package.

## Still to decide

- ~~GUI library~~: decided, Slint (see "Decisions made").
- Quick panel: a full popup, or a simple Walker-style menu first. Slint has
  no layer-shell support built in, so the Waybar popup may need a different
  approach (a small floating window placed by a Hyprland window rule).
- Should the app work with power-profiles-daemon or replace it? ppd also
  writes platform_profile. Check whether Omarchy runs it, and avoid the
  two fighting over the setting.
- App name and license.
- Later features: battery charge limit (the kernel has `acer-wmi-battery`),
  and keyboard backlight.

## How I want to work

- Go phase by phase, one small feature at a time.
- Teach me Rust as we go: explain new concepts simply, and let me write
  parts myself when I ask.
- Plan before big changes. Ask me before any command that writes to /sys,
  loads drivers or uses sudo.
