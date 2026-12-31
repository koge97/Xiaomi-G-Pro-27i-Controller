# Dumping your own firmware

[`tools/xiaomi_dump.py`](../../tools/xiaomi_dump.py) reads the monitor's flash memory over the video cable, without opening the case. It needs native Linux; WSL and virtual machines cannot reach the I²C bus of the graphics card.

> **Experimental, at your own risk.** The script has no code to write or erase the flash, but it puts the monitor in ISP mode, which halts its processor. A black screen during the process is expected. There are no reports yet from other units or hardware revisions.

## Before you start

- Any Python 3 will do; there is nothing to install. An Ubuntu Desktop live USB is enough.
- Use **another monitor** as your main display: the Xiaomi will go black.
- The suggested connection is HDMI to the integrated graphics (the motherboard output), with the Xiaomi's DisplayPort cable unplugged.
- Do not cut the power to the PC or the monitor during the read.
- Do not use `flashrom` with `-w` or `-E` (they write and erase), and do not scan buses with `i2cdetect` or write to them with `i2cset`.

## Steps

**1. Find the monitor.** This does not enter ISP mode. Exactly one line must show `<-- XIAOMI`.

```bash
sudo modprobe i2c-dev
sudo python3 xiaomi_dump.py
```

**2. Read the flash ID.** Turn the Xiaomi off in the system's display settings first. Continue only if the ID and the size look reasonable (this unit has 4 MB).

```bash
sudo python3 xiaomi_dump.py --id
```

**3. Dump it.** The script reads the flash twice and compares both reads.

```bash
sudo python3 xiaomi_dump.py --dump firmware.bin
```

It must end with `OK: both reads match.` If they differ, repeat with another file name and `--chunk 16`.

A live system forgets everything when it shuts down: copy the files to another drive first.

**If the monitor does not come back,** unplug it from the wall for 30 seconds. If the script says it does not answer at `0x49`, ISP is not available on that input; stop there.

## Check your version

The main program is compressed at offset `0x33880`. For firmware 1.0.07, this prints `48622414dcb125245252194358456fd8138dba604a210e06fed41dadfa22ec21`:

```python
import hashlib, zlib
data = open("firmware.bin", "rb").read()
print(hashlib.sha256(zlib.decompressobj(-15).decompress(data[0x33880:])).hexdigest())
```

A different hash means another version or a bad read, and the addresses in these documents may not match.

## Keep it private

Your dump is your backup if the flash ever has to be restored. Do not publish it or attach it to an issue: the firmware belongs to its manufacturers, and it may contain data unique to your unit. Never write someone else's dump to your monitor.
