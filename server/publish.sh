#!/usr/bin/env bash
set -euo pipefail

# Release: cross-compiles `wc3` for all platforms (build.sh), publishes the
# extension to the VS Code Marketplace as one package per platform, each
# with its own binary alone (VS Code downloads the one for its system):
#
#   win32-x64      bin/wc3-windows.exe
#   win32-arm64    bin/wc3-windows.exe (x64: Windows 11 on ARM runs it)
#   linux-x64      bin/wc3-linux
#   darwin-x64     bin/wc3-macos (universal: the same file for both Macs)
#   darwin-arm64   bin/wc3-macos
#
# The version in extension/package.json goes a patch up first; that change
# is committed and pushed as `v<version>`, then a GitHub release
# `v<that version>` is made on that commit with all three binaries, for
# running `wc3 mcp` without the extension (MCP registries, other clients):
# https://github.com/WarRaft/wc3-rs/releases/latest/download/wc3-<os>.
# The marketplace page is extension/MARKETPLACE.md (its pictures from
# GitHub, extension/images/screens); README.md stays the repository's.
# Extra arguments go to `vsce package` (e.g. `./publish.sh --pre-release`).

need() { command -v "$1" >/dev/null 2>&1 || { echo "❌ Missing: $1"; exit 1; }; }
msg()  { echo -e "$*"; }

need vsce
need gh
need jq

SERVER_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
EXT_DIR="$SERVER_DIR/../extension"
BIN_DIR="$EXT_DIR/bin"

# Checked before anything is published: the version's commit goes on top of
# HEAD and is pushed, so GitHub must already have HEAD, and package.json must
# have no changes of its own (they'd go into that commit).
gh auth status >/dev/null 2>&1 || { echo "❌ gh isn't logged in: gh auth login"; exit 1; }
git -C "$SERVER_DIR" fetch --quiet
HEAD_SHA="$(git -C "$SERVER_DIR" rev-parse HEAD)"
git -C "$SERVER_DIR" branch -r --contains "$HEAD_SHA" | grep -q . \
  || { echo "❌ HEAD ($HEAD_SHA) isn't pushed: push it first"; exit 1; }
git -C "$EXT_DIR" diff --quiet HEAD -- package.json \
  || { echo "❌ extension/package.json has uncommitted changes"; exit 1; }

# The version a patch up: every platform's package is the same version.
VERSION="$(jq -r .version "$EXT_DIR/package.json" | awk -F. -v OFS=. '{$3 += 1; print}')"
TAG="v$VERSION"
PACKAGES="$(mktemp -d)"
STASH="$(mktemp -d)"
# Whatever happens, bin/ as it was; package.json too unless published.
PUBLISHED=0
restore() {
  mv "$STASH"/* "$BIN_DIR"/ 2>/dev/null || true
  [[ $PUBLISHED == 1 ]] || git -C "$EXT_DIR" checkout --quiet -- package.json
  rm -rf "$PACKAGES" "$STASH"
}
trap restore EXIT
jq --arg v "$VERSION" '.version = $v' "$EXT_DIR/package.json" > "$PACKAGES/package.json"
mv "$PACKAGES/package.json" "$EXT_DIR/package.json"

# After the version is up: the binaries say it (`wc3 version`, ../cli/build.rs).
msg "🔨 Building server binaries…"
(cd "$SERVER_DIR" && ./build.sh)

# A package per platform: bin/ holds its binary alone while it's made.
TARGETS=(win32-x64:wc3-windows.exe win32-arm64:wc3-windows.exe linux-x64:wc3-linux darwin-x64:wc3-macos darwin-arm64:wc3-macos)
for pair in "${TARGETS[@]}"; do
  target="${pair%%:*}"
  binary="${pair#*:}"
  [[ -f "$BIN_DIR/$binary" || -f "$STASH/$binary" ]] || { echo "❌ Missing: $binary"; exit 1; }
  mv "$STASH"/* "$BIN_DIR"/ 2>/dev/null || true
  for f in "$BIN_DIR"/*; do [[ "$(basename "$f")" == "$binary" ]] || mv "$f" "$STASH"/; done
  msg "\n📦 $target ($binary)…"
  (cd "$EXT_DIR" && vsce package "$@" --readme-path MARKETPLACE.md --target "$target" --out "$PACKAGES/wc3-$target.vsix")
done
mv "$STASH"/* "$BIN_DIR"/ 2>/dev/null || true

msg "\n🚀 Publishing ${TAG}…"
(cd "$EXT_DIR" && vsce publish --packagePath "$PACKAGES"/*.vsix)
PUBLISHED=1

# The bumped version is committed (that file alone) and pushed, so the tag
# names the commit whose package.json says $VERSION.
msg "\n📝 Committing ${TAG}…"
git -C "$EXT_DIR" commit --quiet -m "$TAG" -- package.json
git -C "$EXT_DIR" push --quiet
HEAD_SHA="$(git -C "$EXT_DIR" rev-parse HEAD)"
ASSETS=("$BIN_DIR/wc3-macos" "$BIN_DIR/wc3-linux" "$BIN_DIR/wc3-windows.exe")
for f in "${ASSETS[@]}"; do [[ -f "$f" ]] || { echo "❌ Missing: $f"; exit 1; }; done

msg "\n🏷  GitHub release ${TAG}…"
if gh release view "$TAG" >/dev/null 2>&1; then
  gh release upload "$TAG" "${ASSETS[@]}" --clobber
else
  gh release create "$TAG" "${ASSETS[@]}" \
    --target "$HEAD_SHA" \
    --title "$TAG" \
    --notes "\`wc3\` $VERSION, one binary per system: \`wc3 mcp\` is the MCP server (stdio), \`wc3 server\` the language backend, \`wc3 run\` the game (Warcraft III 1.26a by wc3-run). macOS (universal): \`wc3-macos\`, Linux (x86_64, glibc 2.26 or newer): \`wc3-linux\`, Windows (x86_64): \`wc3-windows.exe\`."
fi

msg "\n✅ Published ${TAG}"
