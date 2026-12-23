#!/usr/bin/env bash
set -euo pipefail

# extension/bin/wc3-linux. On Linux: the system's own (x86-64 or ARM64), by
# its gcc; made on a system of glibc 2.28 (release.yml: manylinux_2_28),
# which VS Code itself needs. On a Mac: x86-64, by a cross toolchain
# (glibc 2.26):
#   brew tap messense/macos-cross-toolchains && brew install x86_64-unknown-linux-gnu
# Not static (musl), as `wc3 run` (the game) loads Vulkan, Wayland, X11 when
# it starts. It needs only glibc: libstdc++ is in it, and libasound is ours
# (linux/asound.c: the system's found when the game first plays a sound).

cd "$(dirname "${BASH_SOURCE[0]}")"
. ./packaging.sh

if [[ "$(uname)" == Linux ]]; then
  LINUX="$(uname -m)-unknown-linux-gnu"
  TOOLS=""
else
  LINUX="x86_64-unknown-linux-gnu"
  TOOLS="$LINUX-"
fi
need "${TOOLS}g++"
rustup target add "$LINUX" >/dev/null 2>&1 || true
ENV="${LINUX//-/_}"
export "CC_$ENV=${TOOLS}gcc" "CXX_$ENV=${TOOLS}g++" "AR_$ENV=${TOOLS}ar" "CXXSTDLIB_$ENV=static=stdc++"
export "CARGO_TARGET_$(tr a-z A-Z <<<"$ENV")_LINKER=${TOOLS}gcc"

linux_libs() {
  # $1 = the manifest, $2 = the folder: libasound.a, libstdc++.a, alsa.pc
  local alsa
  mkdir -p "$2"
  alsa="$(cargo metadata --format-version 1 --manifest-path "$1" --filter-platform "$LINUX" | jq -r '.packages[] | select(.name == "alsa-sys") | .manifest_path')"
  grep -hoE 'pub fn snd_[a-zA-Z0-9_]+' "$(dirname "$alsa")/src/generated.rs" | sed 's/pub fn \(.*\)/X(\1)/' | sort -u > "$2/names.h"
  "${TOOLS}gcc" -O2 -fPIC -I "$2" -c linux/asound.c -o "$2/asound.o"
  rm -f "$2/libasound.a"
  "${TOOLS}ar" rcs "$2/libasound.a" "$2/asound.o"
  cp "$("${TOOLS}g++" -print-file-name=libstdc++.a)" "$2/"
  printf 'Name: alsa\nDescription: linux/asound.c\nVersion: 1.2.0\nLibs: -L%s -lasound -ldl\n' "$2" > "$2/alsa.pc"
}

msg "🐧 $NAME: Linux ($LINUX)…"
LIBS="$TARGET_DIR/$LINUX/wc3-libs"
linux_libs "$MANIFEST" "$LIBS"
PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR="$LIBS" RUSTFLAGS="$RUSTFLAGS -L native=$LIBS" build "$LINUX"
OUT="$DIST_DIR/$NAME-linux"
cp "$TARGET_DIR/$LINUX/release/$NAME" "$OUT"
"${TOOLS}strip" -s "$OUT"
# Only glibc's own: anything else and the language backend wouldn't
# start where it isn't; no newer glibc than VS Code asks for.
FOREIGN="$("${TOOLS}readelf" -d "$OUT" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | grep -vE '^(libc|libm|libdl|libpthread|librt|libutil|ld-linux-x86-64|ld-linux-aarch64|libgcc_s)\.so' || true)"
GLIBC="$("${TOOLS}readelf" -V "$OUT" | grep -oE 'GLIBC_2\.[0-9]+' | sort -t. -k2 -n | tail -1)"
if [[ -n "$FOREIGN" || "${GLIBC#GLIBC_2.}" -gt 28 ]]; then
  echo "❌ $OUT needs what not every Linux has: $FOREIGN $GLIBC"; exit 1
fi
if [[ "$(uname)" == Linux ]]; then
  # It starts, and libasound's stand-in calls and answers as it should.
  "$OUT" version
  gcc -O2 linux/asound.test.c "$LIBS/libasound.a" -ldl -o "$LIBS/asound-test"
  "$LIBS/asound-test"
fi
file "$OUT"
