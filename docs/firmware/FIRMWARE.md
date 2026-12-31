# Xiaomi G Pro 27i firmware (P27QBA-RGPGL / XMI27B2), V1.0.07

Static analysis of the 4 MB dump, without sending anything to the monitor. Addresses are those of the main program in memory (base `0x203800`).

**How to read it**
- **[C]** Confirmed: read directly in the code or the data.
- **[D]** Deduced: the most likely interpretation, without direct proof.
- **[?]** Undetermined.

"Confirmed" means the code does it, not that it was tested on the monitor. `pref` is the settings structure (pointer at `0x3af3f8`). Menu option names are translated and may differ from the monitor's English menu.

Other documents: [PC-COMMANDS.md](PC-COMMANDS.md) (control over DDC) and [OSD-MENU.md](OSD-MENU.md) (menu).

## Summary

1. **Overdrive:** the three levels use the same table; only the gain changes, with the level and the refresh rate.
2. **HDR:** it is a separate picture mode (no. 7), with its own settings and an initial brightness of 100.
3. **Back light:** "Colour combination" sets the light to the average colour of the screen. No DDC command controls it.
4. **EDID:** DisplayPort reaches 180 Hz and HDMI 144 Hz. Setting HDR to "Off" removes HDR from the EDID.
5. **Updates:** over DDC I found no signature check, only size and an XOR.
6. **Protections:** I found no temperature control in the main program.

## 1. Flash contents

Only the first MB holds data; the rest is empty (`FF`). [C]

| Block (flash offset) | Contents |
|---|---|
| `003e66` | Boot: "SPI BOOT", memory test, exception dump. Built on 2022-06-30. Includes 8051 code [D] |
| `01a7e0` | Almost all `FF` |
| `033880` | Main program, 2.1 MB decompressed, AEON R2 CPU |
| `0f97f0`, `0fa180` | Two 18×18 fonts (228 and 303 glyphs) |
| `0fb358` | 20 images of a generic MStar menu |
| `0fc888` | English and Chinese texts of that same menu |

The generic menu mentions VGA, DVI, PIP and quad screen. It is reference material from the chip maker, not features of this monitor. [D]

## 2. Boot and tasks

Main function: `0x282a7f`. [C]

1. Initialises the hardware and opens the serial console.
2. Detects the flash (`0x2615a8`).
3. Loads and validates the EEPROM settings (`0x2848c1`).
4. If factory mode is on, turns on the back light (`0x286383`).
5. Writes the EDIDs if needed (`0x25a5c1`).
6. Checks the factory key (`0x284dec`).
7. Enters an endless loop: signal, power, keys and menu, window state (`0x282337`), timers (`0x2824d8`) and local dimming (`0x2522be`).

Panel power-on: `0x261b05`. Power-off: `0x261a35`. Both honour delays stored at `0x3adf1e`–`0x3adf26`.

## 3. Local dimming

48 × 24 = 1152 zones. Per-frame loop: `0x2ca89e`. [C]

| Step | Function | What it does |
|---|---|---|
| 1 | `0x2c6df6` | Reads the brightness statistics of each zone |
| 2 | `0x2c8381` | Computes the value of each zone |
| 3 | `0x2c5f5d` | Applies a gain table |
| 4 | `0x2c7659` / `0x2c7082` | Spatial filter: spreads light to neighbouring zones |
| 5 | `0x2c7f47` | Temporal filter: smooths changes between frames |
| 6 | `0x2c8b33` | Applies the strength and the per-zone minimum |
| 7 | `0x2c5edb` | Output curve |
| 8 | `0x2c8bb9` | Per-zone compensation and test patterns |
| 9 | `0x2c62c7` / `0x2c82fb` | Sends the values to the LED drivers over SPI |

**Step 6, exact formula** (`g` = strength 0–255, `m` = minimum) [C]:

    if g > 128: g = g + 1
    zone = (g * zone + (256 - g) * 65280 + 128) / 256
    zone = max(zone, m * 256)

With `g = 0` every zone stays at maximum, with no dimming. With `g = 255` the full effect applies.

**Levels** (`0x285f97`, setting at `pref+0x10a`) [C]:

| Level | Value | `78` | `3E` | `4A` | `87` and `49` |
|---|---|---|---|---|---|
| High | 0 | F | 8 | FF | 00 |
| Medium | 1 | B | 6 | FF | 00 |
| Low | 2 | 8 | 1 | FF | F5 |
| Off | 3 | 0 | 0 | 00 | F5 |

- **Brightness curve:** the code uses one table with local dimming (`0x3acd06`: 16, 31, 46, 72, 96, 122, 148, 174, 200, 226, 255) and another without it (`0x3accf0`: 4351 to 65535, almost linear). Each value stands for 10 points of brightness, with interpolation in between.
- **Test patterns:** `0x2c8bb9` includes a half-screen demo, a single lit zone and 9 windows.
- The meaning of registers `78`, `3E`, `87` and `49` comes from the xiaomi-gpro27i-local-dimming project (MIT); I did not deduce it independently.

## 4. HDR

| `pref+0xf9` | Option | Effect |
|---|---|---|
| 0 | Automatic | Enters HDR based on the signal's metadata (`0x209167`) |
| 1 | On | Forces HDR mode |
| 2 | Off | Removes the HDR block from the EDID, so Windows stops offering it |

- HDR always uses **profile 7** (`0x2850d2`). That is why many SDR settings have no influence. [C]
- Switching to or from "Off" rewrites the EDID and reconnects the input: the screen flickers. [C]
- The firmware converts brightness with a knee curve (`0x29ccfe`) based on the peak of the signal and of the panel, capped at 10,000 nits. It also supports HLG (`0x29dce9`). [C]
- There are texts for wrong or missing metadata: default values apply in those cases. [C]
- The final curve and the colour management happen inside the chip. [?]

## 5. Response time

Function `0x287c00`. The three active levels load byte-for-byte identical tables (`0x3acd4c`, `0x3ad16c`, `0x3ad58c`). The difference is the gain [C]:

| Refresh rate | Fastest | Faster | Fast | Standard |
|---|---|---|---|---|
| Up to 100 Hz | 17 | 7 | 3 | overdrive off |
| 101–144 Hz | 37 | 22 | 17 | overdrive off |
| 145 Hz or more | 52 | 33 | 22 | overdrive off |

(decimal values; in the firmware: `11 07 03`, `25 16 11`, `34 21 16`)

- The gain is computed when a picture mode is applied or the option changes. I found nothing that recomputes it frame by frame.
- So with VRR and low FPS, a gain meant for a higher refresh rate might be used. If you see halos only at low FPS, try a lower level. [D]

## 6. Picture modes

Factory values (table `0x3e5e3d`, copied by `0x283c1e`) [C]:

| No. | Mode | Brightness | Gamma | Response | DCR | Colour space |
|---|---|---|---|---|---|---|
| 0 | Standard | 32 | 2.2 | Fast | Off | DCI-P3 |
| 1 | Power saving | 20 | 2.2 | Standard | Off | DCI-P3 |
| 2 | Movie | 50 | 2.4 | Standard | Off | DCI-P3 |
| 3 | Low blue light | 40 | 2.2 | Standard | Off | Native |
| 4 | FPS | 50 | 2.0 | Fast | Off | DCI-P3 |
| 5 | RPG | 50 | 2.4 | Fast | Off | DCI-P3 |
| 6 | MOBA | 50 | 2.4 | Fast | Off | DCI-P3 |
| 7 | HDR | 100 | 2.2 | Standard | Off | Native |

- Shared by all: contrast 75, hue 50, saturation 50, dark scene enhancement 50.
- Sharpness (0–10): 5, except MOBA, which uses 6.
- Temperature: normal in all, except "Low blue light" (LBL tone) and FPS (7200K).
- Dark scene enhancement goes from 40 to 60, in steps of 2.
- In "Power saving", raising the brightness above 60 opens a warning.
- **Standard mode ships in DCI-P3, not sRGB.** For accurate colours on the web and the desktop, choose sRGB.

**Colour spaces:** 0 sRGB, 1 DCI-P3, 2 Adobe RGB, 3 Native. The first three load a conversion (`0x206efb`); Native turns it off and allows choosing the temperature.

**Factory temperatures** (R/G/B gain, maximum 255; the EEPROM may hold a per-unit calibration) [C]:

| Tone | R | G | B | Menu option |
|---|---|---|---|---|
| 5800K | 255 | 240 | 225 | Warm |
| 6950K | 255 | 252 | 252 | Standard |
| 7200K | 254 | 250 | 255 | (FPS mode) |
| 9300K | 226 | 231 | 255 | Cool |
| LBL | 255 | 255 | 179 | (low blue light) |

## 7. EEPROM settings map

The EEPROM stores the `pref` structure as is, in three blocks: `0x00`–`0x97` (factory), `0x98`–`0x13b` (user) and `0x13c`–`0x353` (8 profiles of `0x43` bytes). [C]

| Offset | Contents |
|---|---|
| `0x00`, `0x01` | Validity marks: `58`, `51`. If missing, factory values are restored |
| `0x1d`, `0x25`, `0x2d`, `0x35`, `0x45` | 5800K, 6950K, 7200K, 9300K and LBL calibration (16-bit R, G, B) |
| `0x4f`, `0x50` | Panel SSC: frequency and amplitude |
| `0x51`–`0x54` | Usage counter; saved every 1200 increments |
| `0x7b`–`0x7e` | Second counter, active only in a special state [D: BurnIn] |
| `0x98`–`0x99` | Flags: bit 0 power, bit 1 factory mode, bit 2 BurnIn, bit 14 logo |
| `0xa1`–`0xa2` | Flags: bit 12 EDID protection |
| `0xa7` | Automatic input switching |
| `0xa8` | Aspect ratio |
| `0xac` | Multi-window: the code only ever writes 0 |
| `0xae` | Active input |
| `0xcc` | Language |
| `0xe5`–`0xec` | Brightness of each of the 8 profiles |
| `0xf0` / `0x101` | Current picture mode / game mode |
| `0xf8` | AdaptiveSync (0 from the factory: off) |
| `0xf9` | HDR |
| `0xfa` | Show refresh rate |
| `0xfd` | Game mode |
| `0x109` | Power indicator light |
| `0x10a` | Local dimming |
| `0x10c`–`0x10f` | Back light: on/off, effect, colour, colour combination |
| `0x13b` | Update state: `BB` normal, `AA` just updated |

**Each profile** starts at `0x13c + n × 0x43`: `+0` contrast, `+3` gamma, `+4` response, `+5` dark enhancement, `+6` temperature, `+7` saturation, `+8` hue, `+9` DCR, `+A` colour space, `+B` sharpness, `+C`/`+E`/`+10` user R/G/B gain.

The serial number is read separately, from `0x46bc`.

## 8. Factory menu

Page `0x81`, table `0x3e496c`, 45 items. Factory and BurnIn modes are enabled by holding a specific key at power-on (`0x284dec`). [C]

| Option | What it changes | Risk |
|---|---|---|
| R/G/B 6950K, 9300K, 5800K, 7200K, LBL | Colour calibration | **High**: the calibration is lost |
| Pattern | Shows solid colours | Low |
| BurnIn | Ageing mode | Medium: stays saved |
| EDIDWP | EDID write protection | **High** |
| LOGO | Boot logo | Low |
| Panel SSC Freq / Perm | Panel clock | **High**: may leave you without a picture |
| Reset LightTime | Clears the hours | Medium: irreversible |
| Exit | Leaves the menu | - |

It also shows version `V1.0.07`, date `20240528`, chip `MTK-MT9800UWPT/HF`, panel `ME270QHB-NM1`, serial number and checksum.

The program also contains the texts "ADC", "Tcon", "EEPROM INIT", "FactoryReset" and "DDR SSC", which I could not link to any item on the page.

## 9. EDID per input

| | HDMI 1 and 2 | DisplayPort 1 and 2 |
|---|---|---|
| Declared VRR range | 48–144 Hz | 48–180 Hz |
| 1440p modes | 60, 100, 120, 144 Hz | 60, 100, 120, 144, **165, 180 Hz** |
| FreeSync | Yes | Yes |
| HDMI VRR | Only with AdaptiveSync on | - |
| HDR | PQ; peak ~1037, average ~835 nits | PQ; peak ~1037, average ~872 nits |
| Maximum declared clock | 600 MHz | 730 MHz |

- **165 and 180 Hz** are only in the DisplayID extension, which an old adapter or system may not read. [D]
- The firmware picks among four EDID sets depending on HDR (on or off) and AdaptiveSync (`0x21414b`).
- In the DisplayPort EDIDs, AdaptiveSync does not change the data.

## 10. RGB back light

A separate chip controls it over I²C, address `AA`. Each command is sent twice, 10 ms apart (`0x252a3b`). [C]

| Effect | Message |
|---|---|
| Off | `0A 00` |
| Solid colour | `0A 14 R G B sum` |
| Breathing | `0A 12 R G B p sum` (`p` = `0A`) |
| Effect 3 | `0A 17 30 06` |
| Effect 4 | `0A 15 0A 05` |

The 12 colours are at `0x3277d8`: `0000FF`, `151575`, `30B0B0`, `50FF05`, `BAFF05`, `ED7000`, `FF2500`, `FF0707`, `900090`, `4B00B4`, `4D49BE`, `2002A0`. From the factory, the light is on with the last one.

**Colour combination** (`0x2869d5`): measures the average R/G/B of the screen, smooths the change and sends it as a solid colour. It is an "ambilight" with **a single colour** for the whole light.

**Can the PC control it?** I found no DDC command that reads or changes these settings. An alternative that leaves the firmware alone: with "Colour combination" on, the light follows whatever you show on screen. [D]

## 11. Protections and power-off

- **No signal:** countdown and standby, from `0x2824d8`. [C]
- **Damaged settings:** at boot it corrects out-of-range values (`0x282fb0`) or restores the factory ones.
- **Local dimming:** detects more LEDs than supported ("LED total numbers over SPEC") and SPI start-up failures. I only saw error messages, not a shutdown.
- **HDCP:** handles HDCP 1.x and 2.x, with many failure messages.
- **Temperature:** I found neither texts nor logic. It could be in the LED drivers, the power supply or the 8051 code. [?]

## 12. Debug messages

- The firmware has a serial console and about 1000 diagnostic texts. [C]
- Functions `0x25a5de` and `0x25a5e0` are empty: their messages are not printed in this version.
- Those that use `0x2cba70` and `0x2cbb03` can still reach the console.
- I did not identify the pins or the speed of the port. [?]

## 13. Firmware update

Description based on the code. **Do not send these commands:** they can leave the monitor unusable.

| `CC` command | Function |
|---|---|
| `F0` / `F1` | Buffer address / fixed test `EF CD AB 89` |
| `F2` | Prepares reception and stops normal operation |
| `F3` / `F5` | Read size, position and running sum |
| `F4` | Receives data into RAM |
| `F6` | Changes the reception position |
| `F7` | **Erases and writes the flash from address 0** |
| `F8` | Write status |
| `FA` | Alternative reception: checks the size and computes an XOR |
| `FB` | Marks "just updated" and restarts |

- On this path I found **no cryptographic signature check**. `F7` writes whatever is in the buffer. [C for this code]
- In practice: a wrong file would not be rejected, and the only safe recovery would be an SPI programmer with your original dump.
- I did not determine whether a USB update exists, nor the format of the official file. [?]

## 14. Leftovers of other models

| Name in EDID | Manufacturer (code) | Data |
|---|---|---|
| P27FBA-RA | XMI (Xiaomi) | 1080p, 48–165 Hz |
| AS27UC-PRO | LHC | 4K, 48–68 Hz, 2019 |
| F27G3Q | SKY | 1440p, 48–120 Hz, 2020 |
| FREESYNC70-40, MStar Demo | - | MStar examples |

This data is unused on this monitor: the active sets point to the "Mi Monitor" EDIDs. MPRT, FreeSync Premium, USB-C, PIP and split screen also remain, with no option that turns them on. It suggests a code base shared among several monitors. [D]

## 15. What remains undetermined

- What the chip does with the colour, HDR and overdrive registers.
- The 8051 code in the boot block.
- Thermal control, if any.
- The physical serial port.
- The official update format.
