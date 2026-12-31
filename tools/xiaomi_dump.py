#!/usr/bin/env python3
"""Reads the SPI flash of the Xiaomi G Pro 27i (XMI27B2) over I2C/DDC. Native Linux only.

  sudo python3 xiaomi_dump.py                      finds the monitor (does not enter ISP)
  sudo python3 xiaomi_dump.py --id                 enters ISP and reads the flash ID
  sudo python3 xiaomi_dump.py --dump firmware.bin  dumps the flash twice and compares

It only talks to the bus whose EDID is XMI27B2, and only sends read commands to
the flash: 0x9F (ID), 0x03 and 0x13 (read). There is no code to write or erase.
EXPERIMENTAL: ISP mode halts the monitor's scaler. Read docs/firmware/DUMPING.md first.

The ISP protocol is the one used by flashrom's mstarddc_spi programmer.
SPDX-License-Identifier: GPL-3.0-or-later
"""
import argparse, ctypes, glob, hashlib, os, sys, time

I2C_RDWR, I2C_M_RD = 0x0707, 0x0001
EDID_ADDR, ISP_ADDR = 0x50, 0x49
EDID_ID = bytes.fromhex("00ffffffffffff0061a9b227")
SPI_WRITE, SPI_READ, SPI_END, ISP_RESET = 0x10, 0x11, 0x12, 0x24
READ_ONLY_OPCODES = {0x9F: 1, 0x03: 4, 0x13: 5}   # opcode -> exact length


class Msg(ctypes.Structure):
    _fields_ = [("addr", ctypes.c_uint16), ("flags", ctypes.c_uint16),
                ("len", ctypes.c_uint16), ("buf", ctypes.POINTER(ctypes.c_uint8))]


class Rdwr(ctypes.Structure):
    _fields_ = [("msgs", ctypes.POINTER(Msg)), ("nmsgs", ctypes.c_uint32)]


class Bus:
    def __init__(self, path):
        self.path, self.fd = path, os.open(path, os.O_RDWR)

    def xfer(self, addr, out=None, nread=0):
        import fcntl
        msgs, bufs = [], []
        if out:
            b = (ctypes.c_uint8 * len(out))(*out)
            bufs.append(b)
            msgs.append(Msg(addr, 0, len(out), ctypes.cast(b, ctypes.POINTER(ctypes.c_uint8))))
        rb = None
        if nread:
            rb = (ctypes.c_uint8 * nread)()
            msgs.append(Msg(addr, I2C_M_RD, nread, ctypes.cast(rb, ctypes.POINTER(ctypes.c_uint8))))
        arr = (Msg * len(msgs))(*msgs)
        fcntl.ioctl(self.fd, I2C_RDWR, Rdwr(arr, len(msgs)))
        return bytes(rb) if rb is not None else b""

    def close(self):
        os.close(self.fd)


def is_display_bus(path):
    """Skips the motherboard SMBus (RAM, sensors): GPU buses only."""
    try:
        with open("/sys/class/i2c-dev/%s/name" % os.path.basename(path)) as f:
            name = f.read().strip()
    except OSError:
        return False, "?"
    low = name.lower()
    if "smbus" in low or "piix4" in low or "i801" in low:
        return False, name
    return any(k in low for k in ("amdgpu", "nvidia", "nvkm", "nouveau", "aux", "dpmst", "ddc", "i915")), name


def is_xiaomi(bus):
    try:
        return bus.xfer(EDID_ADDR, b"\x00", 128)[:12] == EDID_ID
    except OSError:
        return False


def find_xiaomi():
    found = []
    for path in sorted(glob.glob("/dev/i2c-*"), key=lambda p: int(p.rsplit("-", 1)[1])):
        ok, name = is_display_bus(path)
        if not ok:
            continue
        try:
            bus = Bus(path)
        except OSError as e:
            print("  %s: %s" % (path, e.strerror))
            continue
        match = is_xiaomi(bus)
        print("  %s  %-34s %s" % (path, name, "<-- XIAOMI" if match else ""))
        if match:
            found.append(path)
        bus.close()
    return found


class Isp:
    def __init__(self, bus, chunk):
        self.bus, self.chunk = bus, chunk

    def enter(self):
        try:
            self.bus.xfer(ISP_ADDR, b"MSTAR")
        except OSError:
            # It may already be in ISP: END confirms it
            self.bus.xfer(ISP_ADDR, bytes([SPI_END]))

    def spi(self, cmd, nread):
        if READ_ONLY_OPCODES.get(cmd[0]) != len(cmd):
            raise RuntimeError("blocked SPI opcode: 0x%02X" % cmd[0])
        self.bus.xfer(ISP_ADDR, bytes([SPI_WRITE]) + bytes(cmd))
        try:
            return self.bus.xfer(ISP_ADDR, bytes([SPI_READ]), nread)
        finally:
            self.bus.xfer(ISP_ADDR, bytes([SPI_END]))

    def jedec(self):
        return self.spi([0x9F], 3)

    def read(self, addr, n):
        cmd = [0x03] + list(addr.to_bytes(3, "big")) if addr + n <= 1 << 24 \
            else [0x13] + list(addr.to_bytes(4, "big"))
        for attempt in range(5):
            try:
                return self.spi(cmd, n)
            except OSError:
                if attempt == 4:
                    raise
                time.sleep(0.05 * (attempt + 1))
                try:
                    self.bus.xfer(ISP_ADDR, bytes([SPI_END]))
                except OSError:
                    pass

    def leave(self):
        for c in (SPI_END, ISP_RESET):
            try:
                self.bus.xfer(ISP_ADDR, bytes([c]))
            except OSError:
                pass


def stable_id(isp):
    ids = [isp.jedec() for _ in range(5)]
    if len(set(ids)) != 1 or ids[0][0] in (0x00, 0xFF):
        raise RuntimeError("Invalid or unstable flash ID: " + ", ".join(i.hex() for i in ids))
    return ids[0]


def dump(isp, size, label):
    out, t0, last = bytearray(), time.time(), 0
    while len(out) < size:
        n = min(isp.chunk, size - len(out))
        out += isp.read(len(out), n)
        now = time.time()
        if now - last > 1 or len(out) == size:
            last, rate = now, len(out) / max(now - t0, 0.001)
            print("\r  %s: %5.1f%%  %.1f KB/s  %d min left   " % (
                label, 100 * len(out) / size, rate / 1024, (size - len(out)) / rate / 60), end="", flush=True)
    print()
    return bytes(out)


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--id", action="store_true")
    ap.add_argument("--dump", metavar="FILE")
    ap.add_argument("--size-mb", type=int, help="force the size if the ID does not give it")
    ap.add_argument("--chunk", type=int, default=64, choices=(8, 16, 32, 64, 128, 256))
    a = ap.parse_args(argv)
    if a.dump and os.path.exists(a.dump):
        sys.exit("%s already exists; use another name." % a.dump)

    print("Video buses:")
    found = find_xiaomi()
    if len(found) != 1:
        sys.exit("Expected 1 bus with the Xiaomi, found %d. Nothing else was done." % len(found))
    if not (a.id or a.dump):
        print("Found on %s. ISP mode was not entered." % found[0])
        return 0

    print("\nThe monitor may go black. If it does not come back, unplug it for 30 seconds.")
    if input("Type YES to enter ISP mode: ").strip().upper() != "YES":
        sys.exit("Cancelled.")
    bus = Bus(found[0])
    isp = Isp(bus, a.chunk)
    try:
        if not is_xiaomi(bus):
            sys.exit("The EDID changed; cancelled.")
        try:
            isp.enter()
        except OSError as e:
            sys.exit("The monitor does not answer at 0x49 (%s). ISP is not available on this input." % e.strerror)
        try:
            jid = stable_id(isp)
            print("Flash ID (JEDEC): %s" % jid.hex(" "))
            size = a.size_mb << 20 if a.size_mb else (1 << jid[2] if 19 <= jid[2] <= 25 else 0)
            print("Size: %s" % ("%d MB" % (size >> 20) if size >= 1 << 20 else "%d bytes" % size))
            if not a.dump:
                return 0
            if not size:
                sys.exit("Could not work out the size; use --size-mb.")
            for i in (1, 2):
                data = dump(isp, size, "read %d/2" % i)
                name = a.dump if i == 1 else a.dump + ".2"
                with open(name, "xb") as f:
                    f.write(data)
                print("  %s  sha256 %s" % (name, hashlib.sha256(data).hexdigest()))
                if len(set(data)) == 1:
                    sys.exit("The whole content is 0x%02X: not a valid dump." % data[0])
                if i == 1:
                    first = data
            if first == data:
                print("OK: both reads match.")
                return 0
            diff = sum(x != y for x, y in zip(first, data))
            print("WARNING: %d bytes differ. Try again with --chunk 16." % diff)
            return 2
        except (OSError, RuntimeError) as e:
            print("\nError: %s" % e)
            return 1
        finally:
            isp.leave()
            print("Reset sent to the monitor.")
    finally:
        bus.close()


if __name__ == "__main__":
    sys.exit(main())
