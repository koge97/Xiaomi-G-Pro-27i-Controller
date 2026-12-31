#!/bin/sh
# Genera dist/: instalador, version portatil y sumas SHA-256. Uso: sh publicar.sh (Git Bash)
set -e
cd "$(dirname "$0")"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
CASA=$(cygpath -w "$HOME"); AQUI=$(cygpath -w "$PWD")
# Sin rutas personales dentro del ejecutable.
export RUSTFLAGS="-Cdlltool=C:/Tools/w64devkit/bin/dlltool.exe --remap-path-prefix=$AQUI=src --remap-path-prefix=$CASA=home"
"$HOME/.cargo/bin/cargo" build --release --locked
python licencias/generar.py
rm -rf dist; mkdir -p dist/portatil
cp target/release/control-xiaomi.exe LICENSE README.md dist/portatil/
cp -r licencias dist/portatil/ && rm -f dist/portatil/licencias/generar.py
ISCC="$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe"
[ -f "$ISCC" ] || ISCC="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
MSYS2_ARG_CONV_EXCL='*' "$ISCC" /Qp "/DVersion=$V" instalador/setup.iss
powershell -NoProfile -Command "Compress-Archive -Path dist/portatil/* -DestinationPath dist/control-xiaomi-$V-portatil.zip"
rm -rf dist/portatil
(cd dist && sha256sum *.exe *.zip > SHA256SUMS.txt && cat SHA256SUMS.txt)
