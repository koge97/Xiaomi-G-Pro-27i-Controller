#!/bin/sh
# Builds dist/: installer, portable version, Linux command line and SHA-256 sums. Usage: sh release.sh (Git Bash)
set -e
cd "$(dirname "$0")"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
HOME_W=$(cygpath -w "$HOME"); HERE_W=$(cygpath -w "$PWD")
# No personal paths inside the executable.
export RUSTFLAGS="-Cdlltool=C:/Tools/w64devkit/bin/dlltool.exe --remap-path-prefix=$HERE_W=src --remap-path-prefix=$HOME_W=home"
"$HOME/.cargo/bin/cargo" build --release --locked
python licenses/generate.py
rm -rf dist; mkdir -p dist/portable
cp target/release/control-xiaomi.exe LICENSE README.md dist/portable/
cp -r licenses dist/portable/ && rm -f dist/portable/licenses/generate.py
ISCC="$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe"
[ -f "$ISCC" ] || ISCC="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
MSYS2_ARG_CONV_EXCL='*' "$ISCC" /Qp "/DVersion=$V" installer/setup.iss
powershell -NoProfile -Command "Compress-Archive -Path dist/portable/* -DestinationPath dist/control-xiaomi-$V-portable.zip"
rm -rf dist/portable
sh linux.sh build --release --locked
mkdir -p dist/control-xiaomi-$V && cp target/linux/x86_64-unknown-linux-musl/release/control-xiaomi LICENSE README.md dist/control-xiaomi-$V/
cp -r licenses dist/control-xiaomi-$V/ && rm -f dist/control-xiaomi-$V/licenses/generate.py
tar --owner=0 --group=0 --mode=755 -C dist -czf dist/control-xiaomi-$V-linux-x86_64.tar.gz control-xiaomi-$V
rm -rf dist/control-xiaomi-$V
(cd dist && sha256sum *.exe *.zip *.gz > SHA256SUMS.txt && cat SHA256SUMS.txt)
