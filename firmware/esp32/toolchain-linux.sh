#!/usr/bin/env bash
# x86_64 GNU/Linux. Install into a user directory, never modify the default toolchain.
set -euo pipefail
prefix="${1:-$HOME/.local/share/freehands-esp-1.90}"
if [[ "$prefix" != /* || -e "$prefix" ]]; then
  echo "Indica una ruta absoluta nueva para el compilador." >&2
  exit 1
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
base=https://github.com/esp-rs/rust-build/releases/download/v1.90.0.0
curl -fsSL --retry 3 "$base/rust-1.90.0.0-x86_64-unknown-linux-gnu.tar.xz" -o compiler.tar.xz
curl -fsSL --retry 3 "$base/rust-src-1.90.0.0.tar.xz" -o src.tar.xz
sha256sum -c <<'SUMS'
1a61e888421574e41b83bdab36d4a98351aa62f575b555c1b49733669ac569c7  compiler.tar.xz
06a4a40325f47ed286057233615dd6b53e738c5e7d404d93d4364ed9f64da599  src.tar.xz
SUMS
tar xf compiler.tar.xz
tar xf src.tar.xz
./rust-nightly-x86_64-unknown-linux-gnu/install.sh --prefix="$prefix" --disable-ldconfig
./rust-src-nightly/install.sh --prefix="$prefix" --disable-ldconfig
rustup toolchain link freehands-esp "$prefix"
