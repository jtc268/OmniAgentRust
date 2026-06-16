#!/usr/bin/env sh
set -eu

PREFIX="${PREFIX:-$HOME/.local/bin}"

echo "Building release binaries..."
cargo build --release --bin omnigent --bin omni

mkdir -p "$PREFIX"
cp target/release/omnigent "$PREFIX/omnigent"
cp target/release/omni "$PREFIX/omni"

echo "Installed:"
echo "  $PREFIX/omnigent"
echo "  $PREFIX/omni"
echo
echo "Try:"
echo "  $PREFIX/omnigent server start --foreground"

