#!/usr/bin/env bash
set -euo pipefail

# extension/bin/wc3-linux (x86-64) and wc3-linux-arm64, from a Mac by cross
# toolchains:
#   brew tap messense/macos-cross-toolchains
#   brew install --ignore-dependencies x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu
# (the dependencies are gdb's: guile, built for half an hour).
# On Linux: the system's own alone, by its gcc, as wc3-linux (build.yml:
# on manylinux_2_28), started too. glibc 2.28 at most, which VS Code needs.
# Not static (musl), as `wc3 run` (the game) loads Vulkan, Wayland, X11 when
# it starts. It needs only glibc: libstdc++ is in it, and libasound is ours
# (linux/asound.c: the system's found when the game first plays a sound).

cd "$(dirname "${BASH_SOURCE[0]}")"
. ./packaging.sh

linux_libs() {
  # $1 = the target, $2 = its tools' prefix, $3 = the folder: libasound.a, libstdc++.a, alsa.pc
  local alsa
  mkdir -p "$3"
  alsa="$(cargo metadata --format-version 1 --manifest-path "$MANIFEST" --filter-platform "$1" | jq -r '.packages[] | select(.name == "alsa-sys") | .manifest_path')"
  grep -hoE 'pub fn snd_[a-zA-Z0-9_]+' "$(dirname "$alsa")/src/generated.rs" | sed 's/pub fn \(.*\)/X(\1)/' | sort -u > "$3/names.h"
  "${2}gcc" -O2 -fPIC -I "$3" -c linux/asound.c -o "$3/asound.o"
  rm -f "$3/libasound.a"
  "${2}ar" rcs "$3/libasound.a" "$3/asound.o"
  cp "$("${2}g++" -print-file-name=libstdc++.a)" "$3/"
  printf 'Name: alsa\nDescription: linux/asound.c\nVersion: 1.2.0\nLibs: -L%s -lasound -ldl\n' "$3" > "$3/alsa.pc"
}

linux() {
  # $1 = the target, $2 = its tools' prefix, $3 = the file
  local env libs out="$DIST_DIR/$3" foreign glibc
  msg "🐧 $NAME: Linux ($1)…"
  need "${2}g++"
  rustup target add "$1" >/dev/null 2>&1 || true
  env="${1//-/_}"
  export "CC_$env=${2}gcc" "CXX_$env=${2}g++" "AR_$env=${2}ar" "CXXSTDLIB_$env=static=stdc++"
  export "CARGO_TARGET_$(tr a-z A-Z <<<"$env")_LINKER=${2}gcc"
  libs="$TARGET_DIR/$1/wc3-libs"
  linux_libs "$1" "$2" "$libs"
  PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR="$libs" RUSTFLAGS="$RUSTFLAGS -L native=$libs" build "$1"
  cp "$TARGET_DIR/$1/release/$NAME" "$out"
  "${2}strip" -s "$out"
  # Only glibc's own: anything else and the language backend wouldn't
  # start where it isn't; no newer glibc than VS Code asks for.
  foreign="$("${2}readelf" -d "$out" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | grep -vE '^(libc|libm|libdl|libpthread|librt|libutil|ld-linux-x86-64|ld-linux-aarch64|libgcc_s)\.so' || true)"
  glibc="$("${2}readelf" -V "$out" | grep -oE 'GLIBC_2\.[0-9]+' | sort -t. -k2 -n | tail -1)"
  if [[ -n "$foreign" || "${glibc#GLIBC_2.}" -gt 28 ]]; then
    echo "❌ $out needs what not every Linux has: $foreign $glibc"; exit 1
  fi
  file "$out"
}

if [[ "$(uname)" == Linux ]]; then
  HOST="$(uname -m)-unknown-linux-gnu"
  linux "$HOST" "" "$NAME-linux"
  # It starts, and libasound's stand-in calls and answers as it should.
  "$DIST_DIR/$NAME-linux" version
  LIBS="$TARGET_DIR/$HOST/wc3-libs"
  gcc -O2 linux/asound.test.c "$LIBS/libasound.a" -ldl -o "$LIBS/asound-test"
  "$LIBS/asound-test"
else
  linux x86_64-unknown-linux-gnu x86_64-unknown-linux-gnu- "$NAME-linux"
  linux aarch64-unknown-linux-gnu aarch64-unknown-linux-gnu- "$NAME-linux-arm64"
fi
