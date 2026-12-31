#!/bin/sh
# Builds dist/: installer, portable version and SHA-256 sums. Usage: sh release.sh (Git Bash)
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
(cd dist && sha256sum *.exe *.zip > SHA256SUMS.txt && cat SHA256SUMS.txt)
