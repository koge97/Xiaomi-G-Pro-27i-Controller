<div align="center">
<img src="icon/app.png" width="96" alt="">

# Xiaomi G Pro 27i Controller

Control the **Xiaomi G Pro 27i Mini LED** monitor from Windows 11: brightness, contrast, **local dimming**, HDR and input.

[**Download**](https://github.com/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest) · [Firmware analysis](docs/firmware/README.md)

<img src="docs/img/window.png" width="760" alt="Main window on the desktop">
</div>

## Features

- **Local dimming from the PC:** Off, Low, Medium and High. Windows offers no way to do this.
- **Automatic local dimming:** switches to High when HDR turns on, and back to the previous level in SDR.
- **Windows HDR** toggle, for this monitor only.
- **Brightness, contrast and input** (DisplayPort 1/2, HDMI 1/2).
- **Quick panel in the tray**, Windows 11 style, with two layouts.
- **Global keyboard shortcuts** of your choice.
- **Several monitors** of this model, together or one by one.
- **Command line**, for scripts.
- **English and Spanish.** It follows the Windows language; you can change it in *About*.

<div align="center">
<img src="docs/img/quick-panel.png" width="420" alt="Quick panel above the taskbar">
</div>

## Requirements

- Xiaomi G Pro 27i (`P27QBA-RGPGL`, listed as `XMI27B2`).
- An **NVIDIA** graphics card, with the monitor connected to it.
- 64-bit Windows 11.

Local dimming is only unlocked if the program recognises the panel and the firmware (**1.0.0.7**). Everything else still works with other versions.

## Installation

[Releases](https://github.com/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest) has two options:

- `control-xiaomi-x.y.z-setup.exe`: installer. Does not need administrator rights.
- `control-xiaomi-x.y.z-portable.zip`: unzip and run.

The program is not signed, so Windows may show a SmartScreen warning. You can check your download against `SHA256SUMS.txt`, or build it yourself.

## Usage

Left-click the tray icon for the quick panel. Right-click it to open the window, start with Windows or quit. Closing the window leaves the program in the tray.

```
control-xiaomi status
control-xiaomi brightness 60
control-xiaomi contrast 75
control-xiaomi local off|low|medium|high
control-xiaomi hdr on|off
control-xiaomi input dp1|dp2|hdmi1|hdmi2
control-xiaomi monitor 2 brightness 60   (with several; 1 = leftmost)
control-xiaomi --tray                    (icon only)
```

Every command also works in Spanish (`estado`, `brillo`, `contraste`, `local alto`, `entrada`, `--bandeja`), and the reply comes in the language of the command.

**Good to know**

- The local dimming change is temporary: it is lost when the monitor is unplugged, and the monitor's own menu may show another level.
- If something looks wrong, choose Off or unplug the monitor for a few seconds.

## Safety

- It can only send a **closed list of commands** ([`src/ddc.rs`](src/ddc.rs)). Factory, EEPROM and firmware-update commands are not on it.
- It reads every local dimming, brightness and contrast change back. If a local dimming change fails halfway, it tries to restore the previous state.
- It does not connect to the internet.

It has been tested on a single unit. Support for several monitors was only tested by simulating the second one. There is no warranty: use it at your own risk.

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

`release.sh` (Git Bash) also builds the installer with [Inno Setup 6](https://jrsoftware.org/isinfo.php); it needs Python.

| File | Contents |
|---|---|
| `src/ddc.rs` | Frames and list of allowed commands |
| `src/engine.rs` | Verified changes, rollback and tests against a simulated monitor |
| `src/win.rs` | NVAPI, displays and HDR |
| `src/flyout.rs`, `src/shell.rs`, `src/hotkeys.rs` | Quick panel, Windows integration and shortcuts |
| `src/lang.rs` | Language selection |
| `ui/app.slint` | Interface |
| `tools/xiaomi_dump.py` | Read-only flash dumper for Linux, separate from the app |

## Licence

Created by [Koge](https://github.com/koge97). [GPL 3.0 or later](LICENSE).

It includes third-party code under its own licences, in [`licenses`](licenses). Part of the communication with the monitor is ported from [xiaomi-gpro27i-local-dimming](https://github.com/abdull935/xiaomi-gpro27i-local-dimming) (MIT).

Unofficial project, not affiliated with Xiaomi. Trademarks belong to their owners.
