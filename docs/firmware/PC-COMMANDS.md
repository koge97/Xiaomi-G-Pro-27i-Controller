# Xiaomi G Pro 27i (XMI27B2, firmware 1.0.07): commands from the PC

Obtained by reading the decompiled firmware. "Read" = also confirmed on the monitor. Of the writes, only brightness (`10`), contrast (`12`) and the local dimming registers through `CC A7` were tested; the rest are **untested**.

> Several commands in this list can leave the monitor unusable. Do not send the ones marked RISK, AVOID, DANGER or DO NOT USE.

## 1. Standard VCP (DDC/CI 0x37; read `01 xx`, write `03 xx HH LL`)

| VCP | Function | Read | Write |
|---|---|---|---|
| 02 / 52 | Change notice / active control | yes | 02: 1 = dismiss notice |
| 04 | Factory reset | - | !=0 runs it. RISK: erases settings |
| 05 | Reset brightness and contrast | - | !=0: brightness 32, contrast 75 |
| 06 | Accepted, no effect | - | - |
| 08 | Reset colour | - | !=0 runs it |
| 0B | Temperature increment | yes | no |
| 0C | Colour temperature | yes | AVOID: values >=3 store 0x0B in "colour space", which only has 0-3 |
| 0E 20 30 3E | Analogue geometry/clock | fixed value | accepted, no effect |
| 10 | Brightness 0-100 | read | yes; ignored while DCR is on |
| 12 | Contrast 0-100 | read | yes |
| 14 | Colour temperature | yes | 05 standard, 0B warm, 08 cool, 0C custom |
| 16 18 1A | R / G / B gain 0-100 | yes | yes; switches to "custom" |
| 1E | Auto setup | yes | useless on digital inputs |
| 53 | Test pattern 0-5 | - | AVOID (service) |
| 60 | Input | yes | 11 HDMI1, 12 HDMI2, 0F DP1, 10 DP2 |
| 62 | Volume | yes | yes, with no limit of its own: use 0-100 |
| 68 | Language 0-17 | yes | yes |
| 6C 6E 70 | R / G / B black level | yes | yes |
| 77 | BurnIn mode 1/0 | - | AVOID (factory) |
| AA AC AE | Orientation, H freq., V freq. | yes | no |
| B2 B4 B6 A8 | Panel type and similar | fixed value | no |
| C0 | Hours of use | read | no |
| C6 C8 C9 DF FD | Key, controller, firmware, MCCS, vendor | read | no |
| CA | OSD lock (1 locks, 2 releases) | yes | yes (effect inferred from the standard) |
| CC | Language, standard table | yes | yes |
| D6 | Power | yes | 1 on, 2-4 standby, 5 off |
| DC | Mode | yes | 0 only: sets colour space to "Native" |
| E3 ED | Internal state | yes | no |
| F4 | Save to EEPROM | - | !=0 |

No VCP exists for local dimming, HDR, overdrive, gamma, sharpness, DCR or the RGB back light.

Missing from the list the monitor declares (capabilities), but present: 0B 0C 0E 1E 20 30 3E 53 62 68 6C 6E 70 77 7B CA CC DC F4.

**Timing** (measured over DisplayPort at 180 Hz on an NVIDIA card): answers follow a rhythm of about 5.5 ms, one frame. Reading too early *or too late* returns noise instead of the answer, and reading again does not bring it back: the question has to be repeated. With a 2 ms pause before asking, waiting 6 ms worked 30 times out of 30, 8 ms only 11 and 25 ms less than half. The best wait probably changes with the refresh rate, so it is better to try several and keep the one that works.

## 2. Other MCCS commands

07 timing report; 0C save settings; F3 request capabilities; C6/C8 read/write two-byte VCP codes.

## 3. VCP 7B (subcommands, undeclared)

- Read: 04 hours; 23/24 status and read of a 0x414-byte table; 25 five-byte data; 34 colour; 36 brightness+contrast.
- Write: 01 and 02 internal states; 03 RISK, clears hours + factory reset; 20/21/22 RISK, writes a 0x414-byte table to EEPROM; 31 AVOID, writes an out-of-range preset; 32 save; 33 RGB; 35 brightness and contrast together (FF = leave unchanged, FE = default).

## 4. Vendor, `CC` + subcommand

- Reads without side effects: 36 panel ID (read); 3A version "1.1.7"; 3F string; 8D 8E 8F buffer/checksum; A8 <32-bit address> read register (read); A9 AC F0 F1 F3 F5 F8 F9 FD FE FF status.
- Volatile writes: A7 <address> <value> write register (this is how local dimming is controlled); 3E direct brightness.
- AVOID (calibration/test): 29 2E 30 31 34 35 37 38 3B 3C 43 89 90 D0 D1 D2.
- DANGER, firmware update: F2 F4 F6 F7 FA. FB sets a flag in EEPROM and restarts.
- CAUTION, calibration group: 32 33 39 40-42 44 46-49 50-54 56-5F 61 62 71 80 84 86 98 99 9A-9C 9F... Before running any of them, even the read-only ones, the firmware sets local dimming to Medium and brightness to 100%.
- A0-A6 AA AB AD B0 B1: do nothing.

## 5. Factory: DO NOT USE

- FB (read `01 FB xx`, write `03 FB xx`): 10 12 14 16 18 1A 62 CC settings; 04 and E0 reset; E1 opens the factory menu; E2 leaves it; E4 BurnIn; E5 save; E6 factory mode with base values; F0 F1 EDID protection; F8 F9 read/WRITE EEPROM blocks (EDID, keys, tables).
- C0: 09 reads EEPROM; 02 writes it (factory mode only); 11 03 / 11 00 enters / leaves factory mode.

## 6. Local dimming

Setting at pref+0x10a: 0 High, 1 Medium, 2 Low, 3 Off. Menu: page 0x34 -> 0x2860d4 -> 0x285f97.

| Level | 78 (high nibble) | 3E (low nibble) | 4A | 8C bit 6 | 87 and 49 |
|---|---|---|---|---|---|
| High | F | 8 | FF | 1 | 00 |
| Medium | B | 6 | FF | 1 | 00 |
| Low | 8 | 1 | FF | 1 | F5 |
| Off | 0 | 0 | 00 | 0 | F5 |

Registers 0x2E8000xx through CC A7. Also, 0x042C bit 2: 1 = local dimming, 0 = global backlight.

The values match those of the xiaomi-gpro27i-local-dimming project. The registers are volatile and do not update pref+0x10a: the OSD may show another value.

EDID over DP: HDR10 (PQ), peak ~1037 nits, average ~872, minimum ~0.04. It declares neither zones nor local dimming.
