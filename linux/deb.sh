#!/bin/sh
# Builds dist/control-xiaomi_VERSION_amd64.deb on Ubuntu 26.04 or later. Needs Rust, libgtk-4-dev and libadwaita-1-dev.
set -e
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
RUSTFLAGS="--remap-path-prefix=$PWD=src --remap-path-prefix=$HOME=home" cargo build --release --locked --features gnome
BIN=${CARGO_TARGET_DIR:-target}/release/control-xiaomi
LIBC=$(grep -aoE 'GLIBC_2\.[0-9]+' "$BIN" | sort -Vu | tail -1 | cut -d_ -f2)
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT; chmod 755 "$D"
install -Dm755 "$BIN" "$D/usr/bin/control-xiaomi"
cp -r linux/share "$D/usr/"; find "$D/usr/share" -type d -exec chmod 755 {} +; find "$D/usr/share" -type f -exec chmod 644 {} +
install -Dm644 linux/60-control-xiaomi.rules "$D/usr/lib/udev/rules.d/60-control-xiaomi.rules"
install -d "$D/usr/lib/modules-load.d"; echo i2c-dev > "$D/usr/lib/modules-load.d/control-xiaomi.conf"
install -Dm644 LICENSE "$D/usr/share/doc/control-xiaomi/copyright"
install -Dm644 -t "$D/usr/share/doc/control-xiaomi/licenses" licenses/*.txt
mkdir "$D/DEBIAN"
cat > "$D/DEBIAN/control" <<C
Package: control-xiaomi
Version: $V
Architecture: amd64
Maintainer: Koge <44419208+koge97@users.noreply.github.com>
Depends: libc6 (>= $LIBC), libgtk-4-1 (>= 4.18), libadwaita-1-0 (>= 1.7)
Recommends: gnome-shell-extension-appindicator
Section: utils
Priority: optional
Homepage: https://github.com/koge97/Xiaomi-G-Pro-27i-Controller
Description: Controls the Xiaomi G Pro 27i monitor
 Brightness, contrast, local dimming and input over the video cable,
 from a GNOME window, a tray icon or the command line.
C
cat > "$D/DEBIAN/postinst" <<'C'
#!/bin/sh
set -e
if [ "$1" = configure ] && [ -d /run/systemd/system ]; then
    modprobe i2c-dev || true
    udevadm control --reload || true
    udevadm trigger --subsystem-match=i2c-dev || true
fi
C
chmod 755 "$D/DEBIAN/postinst"
mkdir -p dist
dpkg-deb --root-owner-group --build "$D" "dist/control-xiaomi_${V}_amd64.deb"
