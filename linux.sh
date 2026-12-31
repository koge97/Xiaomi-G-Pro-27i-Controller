#!/bin/sh
# Builds the Linux command line from Windows (Git Bash). Usage: sh linux.sh build --release | test --no-run
set -e
cd "$(dirname "$0")"
# The build tools need dlltool, but finding the whole of w64devkit would make rustc use its gcc.
mkdir -p target/tools
cp -u /c/Tools/w64devkit/bin/dlltool.exe /c/Tools/w64devkit/bin/as.exe target/tools/
PATH="$PWD/target/tools:$HOME/.cargo/bin:$PATH" cargo "$@" --target-dir target/linux --target x86_64-unknown-linux-musl
