#!/usr/bin/env bash
set -euo pipefail

# extension/bin/wc3-macos: universal (arm64 and x86-64), on a Mac of either.

cd "$(dirname "${BASH_SOURCE[0]}")"
. ./packaging.sh

need lipo
rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1 || true
# Homebrew's llvm-ar, where there is one.
[[ -x /usr/local/opt/llvm/bin/llvm-ar ]] && export AR=/usr/local/opt/llvm/bin/llvm-ar

msg "📦 $NAME: universal macOS binary…"
build aarch64-apple-darwin
build x86_64-apple-darwin
OUT="$DIST_DIR/$NAME-macos"
lipo -create -output "$OUT" \
  "$TARGET_DIR/aarch64-apple-darwin/release/$NAME" \
  "$TARGET_DIR/x86_64-apple-darwin/release/$NAME"
/usr/bin/strip -x "$OUT" || true
file "$OUT"
