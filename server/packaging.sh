# Sourced by package-macos.sh, package-linux.sh and package-windows.sh: from
# server/, so that .cargo/config.toml (the cross linkers) applies. Each
# makes one system's `wc3` (../cli) in extension/bin/, as extension.js
# expects it: vsce packages only files inside the folder of package.json.
# $MANIFEST, $NAME, $TARGET_DIR (where cargo builds), $DIST_DIR.

need() { command -v "$1" >/dev/null 2>&1 || { echo "❌ Missing: $1"; exit 1; }; }
msg()  { echo -e "$*"; }

need cargo
need jq
need rustup
need file

MANIFEST="../cli/Cargo.toml"
DIST_DIR="../extension/bin"
mkdir -p "$DIST_DIR"
META="$(cargo metadata --no-deps --format-version 1 --manifest-path "$MANIFEST")"
NAME="$(jq -r '.packages[0].name' <<<"$META")"
TARGET_DIR="$(jq -r '.target_directory' <<<"$META")"

export RUSTFLAGS="${RUSTFLAGS:-} -C strip=symbols"
build() { cargo build --release --features native --manifest-path "$MANIFEST" --target "$1"; }
