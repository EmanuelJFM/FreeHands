#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${IDF_PATH:?Activa el entorno de ESP-IDF 5.4.2}"
cargo "+${FH_TOOLCHAIN:-freehands-esp}" build --locked --release --lib --target xtensa-esp32-none-elf -Zbuild-std=core,alloc
idf.py build
mkdir -p dist
cp build/bootloader/bootloader.bin build/partition_table/partition-table.bin build/freehands_esp32.bin prepare.py requirements.txt README.md dist/
(cd dist && sha256sum *.bin > SHA256SUMS)
