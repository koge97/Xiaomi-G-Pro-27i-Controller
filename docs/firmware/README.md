# Firmware analysis

What is inside the Xiaomi G Pro 27i (`P27QBA-RGPGL`, EDID `XMI27B2`, firmware 1.0.07) and how it works.

| Document | Contents |
|---|---|
| [FIRMWARE.md](FIRMWARE.md) | Structure, boot, local dimming, HDR, overdrive, picture modes, EEPROM, EDID, back light and updates |
| [PC-COMMANDS.md](PC-COMMANDS.md) | Commands the monitor accepts from the PC, and which ones must not be used |
| [OSD-MENU.md](OSD-MENU.md) | Reconstructed menu and texts of features that do not appear in it |
| [OSD-SCREENS.md](OSD-SCREENS.md) | Pictures of every menu page, the pop-up windows and the factory menu, in English |
| [DUMPING.md](DUMPING.md) | How to read the flash of your own monitor, with the script and its risks |

## Main findings

- **Windows cannot see local dimming.** No standard DDC/CI code controls it, only vendor commands that write chip registers.
- **The change is temporary.** Those registers do not update the saved setting, so the monitor's menu may show another level.
- **With local dimming off in the menu, the monitor enters HDR without it.** If software turns it on, going back to SDR turns it off (measured on the monitor).
- **Fast, Faster and Fastest use the same overdrive table.** Only the gain changes, and it also rises with the refresh rate. Standard turns overdrive off.
- **Standard mode ships in DCI-P3**, not sRGB.
- **180 Hz over DisplayPort only.** HDMI reaches 144 Hz.
- **"Colour combination"** sets the back light to the average colour of the screen.
- **Leftovers of other features and models:** Picture-in-Picture, split screen, MPRT and USB-C, with nothing that turns them on.

## How it was done

1. Dump of the monitor's own flash memory, read-only (see [DUMPING.md](DUMPING.md)).
2. Decompression of the main program (AEON R2 CPU) and analysis in Ghidra.
3. Cross-check of the main tables against the binary.
4. DDC/CI reads on the monitor to confirm whatever could be confirmed.

The dump and the decompiled code are **not published**, and neither are the raw graphics; only the reconstructed screens are. They belong to their manufacturers, and a dump may contain data unique to each unit. Please do not ask for them in the issues.
