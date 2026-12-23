#!/usr/bin/env bash
set -euo pipefail

# extension/bin/wc3-windows.exe: x86-64, by MinGW from a Mac or Linux
# (brew install mingw-w64; apt install gcc-mingw-w64-x86-64
# g++-mingw-w64-x86-64). Windows 11 on ARM runs it too.

cd "$(dirname "${BASH_SOURCE[0]}")"
. ./packaging.sh

need x86_64-w64-mingw32-g++
rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1 || true
[[ -x /usr/local/opt/llvm/bin/llvm-ar ]] && export AR=/usr/local/opt/llvm/bin/llvm-ar

msg "🪟 $NAME: Windows (x86_64-pc-windows-gnu)…"
build x86_64-pc-windows-gnu
OUT="$DIST_DIR/$NAME-windows.exe"
cp "$TARGET_DIR/x86_64-pc-windows-gnu/release/$NAME.exe" "$OUT"
x86_64-w64-mingw32-strip -s "$OUT"
# Only Windows' own DLLs: one of MinGW's (libstdc++-6.dll ...) isn't on
# a clean Windows, and the server wouldn't start (0xC0000135).
FOREIGN="$(x86_64-w64-mingw32-objdump -p "$OUT" | sed -n 's/.*DLL Name: //p' | grep -viE '^(kernel32|advapi32|userenv|ws2_32|bcrypt|bcryptprimitives|ntdll|ole32|oleaut32|shell32|user32|gdi32|crypt32|secur32|ncrypt|shlwapi|dwmapi|imm32|uxtheme|winmm|propsys|iphlpapi|combase|rpcrt4|setupapi|dxgi|d3d12|d3dcompiler_47|dbghelp|opengl32|msvcrt|api-ms-win-.*)\.dll$' || true)"
if [[ -n "$FOREIGN" ]]; then
  echo "❌ $OUT needs DLLs a clean Windows hasn't: $FOREIGN"; exit 1
fi
file "$OUT"
