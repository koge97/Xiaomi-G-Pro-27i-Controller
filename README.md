<div align="center">
<img src="icon/app.png" width="96" alt="">

# Xiaomi G Pro 27i Controller

**Your Xiaomi G Pro 27i, one click away. Simple to use, and right at home in Windows 11 and macOS.**

Brightness, contrast, **local dimming**, HDR and input, without reaching for the joystick behind the monitor.

[**Download**](https://github.com/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest) · [Website](https://koge97.github.io/Xiaomi-G-Pro-27i-Controller/) · [Firmware analysis](docs/firmware/README.md)

<img src="docs/img/window.png" width="760" alt="Main window on the desktop">
</div>

## Simple by design

- **Open it and it works.** It finds the monitor on its own: no setup, no accounts, no drivers to add.
- **Everything in one click.** Click the tray icon, move a slider, done. Click anywhere else and the panel goes away.
- **Plain controls.** One screen with sliders, switches and buttons, and no codes or technical menus.
- **Out of the way.** It lives in the tray and can start with Windows.
- **A single file.** Install it, or just run the portable version.

## Made to look like Windows 11

<div align="center">
<img src="docs/img/quick-panel.png" width="560" alt="Quick panel above the taskbar">
</div>

It follows the Windows 11 design language, so it feels like part of the system:

- **Mica** in the main window and **acrylic** in the quick panel, tinted by your own wallpaper.
- A **quick panel** that slides out from behind the taskbar, like the system's volume and network panels.
- Your **accent colour** and your **light or dark theme**, picked up automatically.
- **Rounded corners, Fluent icons and the Segoe UI Variable font**, as in Windows Settings.
- **Smooth, short animations**, which turn off if you disable them in Windows.
- A **tray icon** that adapts to the colour of your taskbar.

## And on the Mac

<div align="center">
<img src="docs/img/mac-window.png" width="500" alt="Settings window on the Mac"> <img src="docs/img/mac-panel.png" width="286" alt="Menu bar panel on the Mac">
</div>

A native SwiftUI app with **Liquid Glass**: a menu bar panel laid out like the system's own, and a settings window like System Settings. It has the same local dimming, brightness, contrast, HDR and input controls, and keeps your level too. Keyboard shortcuts are only on Windows for now.

## And on GNOME, experimental

<div align="center">
<img src="docs/img/gnome-window.png" width="262" alt="GNOME app window"> <img src="docs/img/gnome-panel.png" width="310" alt="Brightness and local dimming in GNOME's Quick Settings"> <img src="docs/img/gnome-panel-dark.png" width="310" alt="Local dimming levels in Quick Settings, dark style">
</div>

A GTK 4 and libadwaita window that follows your accent colour and light or dark style, and an extension that adds brightness, contrast and local dimming to **Quick Settings**, next to the volume. These pictures were taken with a simulated monitor: it has not been tried with a real one yet.

## Features

- **Local dimming from the PC:** Off, Low, Medium and High. Windows offers no way to do this.
- **Keeps your level:** one for SDR and another for HDR. The monitor forgets them when it turns off, after sleep or when HDR changes; the app puts them back.
- **Windows HDR** toggle, for this monitor only.
- **Brightness, contrast and input** (DisplayPort 1/2, HDMI 1/2).
- **Two quick panel layouts:** every control, or just brightness and local dimming.
- **Global keyboard shortcuts** of your choice.
- **One-click local dimming**, if you prefer the tray icon to switch between Off and High. The icon shows whether it is on.
- **Several monitors** of this model, together or one by one.
- **Command line**, for scripts, with JSON output and exit codes. Also on Linux.
- **Diagnostics** to paste in a bug report, and a button to **check for updates**.
- **English and Spanish.** It follows the Windows language; you can change it in *About*.

## Requirements

| | Tested on real hardware | Experimental: written from public documentation, not tested |
|---|---|---|
| **Monitor** | Xiaomi G Pro 27i (`P27QBA-RGPGL`, listed as `XMI27B2`) | Redmi G Pro 27 (`XMIB015`) |
| **Graphics card** (PC) | NVIDIA | AMD, Intel |
| **System** | 64-bit Windows 11; macOS 27 on Apple Silicon (M5) | 64-bit Windows 10 (1809 or later), macOS 26, other Apple Silicon Macs, Linux |

With an Intel card, Windows may ask you to run the program as administrator. If you try any of the experimental combinations, please [open an issue](https://github.com/koge97/Xiaomi-G-Pro-27i-Controller/issues) with the output of `control-xiaomi probe`, whether it works or not.

Local dimming is only unlocked if the program recognises the panel and the firmware (**1.0.0.7**). Everything else still works with other versions.

## Installation

[Releases](https://github.com/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest) has these options:

- `control-xiaomi-x.y.z-setup.exe`: installer. Does not need administrator rights.
- `control-xiaomi-x.y.z-portable.zip`: unzip and run.
- `control-xiaomi-x.y.z-mac.zip`: Mac app, for Apple Silicon and macOS 26 or later. Unzip it and move the app to Applications.
- `control-xiaomi_x.y.z_amd64.deb`: GNOME app for Ubuntu 26.04 or later (experimental).
- `control-xiaomi-x.y.z-linux-x86_64.tar.gz`: command line for Linux (experimental).

The program is not signed, so Windows may show a SmartScreen warning. macOS blocks it the first time: open it once, then go to System Settings, *Privacy & Security*, and choose *Open Anyway*. You can check your download against `SHA256SUMS.txt`, or build it yourself.

## Usage

Left-click the tray icon for the quick panel. Right-click it to open the window, start with Windows or quit. Closing the window leaves the program in the tray.

```
control-xiaomi status
control-xiaomi brightness 60
control-xiaomi contrast 75
control-xiaomi local off|low|medium|high
control-xiaomi toggle                    (local dimming: Off / High)
control-xiaomi hdr on|off
control-xiaomi input dp1|dp2|hdmi1|hdmi2
control-xiaomi probe                     (diagnostics; changes nothing)
control-xiaomi monitor 2 brightness 60   (with several; 1 = leftmost)
control-xiaomi --tray                    (icon only)
```

Every command also works in Spanish (`estado`, `brillo`, `contraste`, `local alto`, `entrada`, `--bandeja`), and the reply comes in the language of the command.

`status` and `probe` accept `--json`. Exit codes: 0 done, 1 error, 2 wrong command, 10 monitor not found, 11 no answer, 12 change not accepted, 13 unknown firmware, 14 change left halfway. PowerShell does not wait for window programs unless you use their output: `control-xiaomi status | Out-Host; $LASTEXITCODE`.

**Linux:** load the I2C driver with `sudo modprobe i2c-dev` and run the program with `sudo`, or give your user access to `/dev/i2c-*`. Add `--hdr` if the monitor is showing HDR.

**GNOME app (experimental):** a native window made with GTK 4 and libadwaita, with a tray icon, for Ubuntu 26.04 or later. It has only been tried with a simulated monitor so far. It also adds brightness, contrast and local dimming to Quick Settings, with an extension for GNOME 48 to 50 (tested on 50): open the app menu, **Add to Quick Settings**. After installing the package, sign out and back in first. `sh linux/deb.sh` builds the package, which also sets the permissions, so it does not need `sudo` to run.

**Mac app:** tested on an M5 with macOS 27 at 180 Hz, including local dimming and HDR. With several monitors, the panel drives all of them at once, or one at a time with a selector: choose it in *General*. `sh mac/build.sh` builds it with Xcode's command line tools and Rust. It uses display functions Apple does not document, so a macOS update could break it.

**Good to know**

- The local dimming change is temporary: unless you turn on *Keep my level*, it is lost when the monitor turns off, and the monitor's own menu may show another level.
- If something looks wrong, choose Off or unplug the monitor for a few seconds.

## Safety

- It can only send a **closed list of commands** ([`src/protocol.rs`](src/protocol.rs)). Factory, EEPROM and firmware-update commands are not on it.
- It reads every local dimming, brightness and contrast change back. If a local dimming change fails halfway, it tries to restore the previous state.
- It never connects to the internet on its own. *Check for updates* asks GitHub for the latest version number, only when you click it.

It has been tested on a Xiaomi G Pro 27i, on an NVIDIA card with Windows 11 and on an M5 Mac with macOS 27. Users have reported that several monitors work on Windows and on the Mac; on Linux that was only tested by simulating them. There is no warranty: use it at your own risk.

## Firmware analysis

This program started out of curiosity about the monitor's firmware. The findings are in [`docs/firmware`](docs/firmware/README.md): how local dimming works inside, the overdrive tables, the picture modes, the EEPROM map and the list of commands. There is also a [script to dump the flash of your own monitor](docs/firmware/DUMPING.md) from Linux; read the warnings first.

## Building

1. Install [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` target.
2. Extract [w64devkit](https://github.com/skeeto/w64devkit/releases) to `C:\Tools\w64devkit`. Do not add it to the PATH.
3. Run:

```
cargo test
cargo build --release
```

`linux.sh` (Git Bash) builds the Linux version from Windows; it needs the `x86_64-unknown-linux-musl` target. `release.sh` also builds the installer with [Inno Setup 6](https://jrsoftware.org/isinfo.php); it needs Python.

| File | Contents |
|---|---|
| `src/protocol.rs` | Registers, levels and the closed list of messages |
| `src/monitor.rs` | Reads and checked changes, with rollback; tests against a simulated monitor |
| `src/hub.rs`, `src/cli.rs` | Several monitors, the kept level and the command line |
| `src/gpu/` | NVIDIA, AMD and Intel drivers |
| `src/win.rs`, `src/linux.rs`, `src/display.rs` | What each system does its own way; displays and HDR |
| `src/app.rs` | Window, tray icon and quick panel (Windows) |
| `src/gnome.rs`, `linux/` | GNOME app and Debian package |
| `mac/`, `src/mac.rs`, `src/ffi.rs` | Mac app in Swift, and its link to the engine |
| `src/flyout.rs`, `src/shell.rs`, `src/hotkeys.rs` | Quick panel, Windows integration and shortcuts |
| `src/lang.rs` | Language selection |
| `ui/app.slint` | Interface |
| `site/` | Website, made with Astro: `npm ci && npm run dev` |
| `tools/xiaomi_dump.py` | Read-only flash dumper for Linux, separate from the app |

## Licence

Created by [Koge](https://github.com/koge97). [GPL 3.0 or later](LICENSE).

Third-party licences are in [`licenses`](licenses). The communication with the monitor was rewritten for version 0.7.0 from our own [firmware analysis](docs/firmware/README.md). Earlier versions included code ported from [xiaomi-gpro27i-local-dimming](https://github.com/abdull935/xiaomi-gpro27i-local-dimming) (MIT), whose notice is kept; the Redmi model code also comes from that project.

Unofficial project, not affiliated with Xiaomi. Trademarks belong to their owners.
