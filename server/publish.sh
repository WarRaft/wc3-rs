#!/usr/bin/env bash
set -euo pipefail

# A release, all of it from this Mac: the version in extension/package.json
# a patch up, committed (with cli/Cargo.lock, what it's built from) and
# tagged v<version>; every system's binary built (build.sh), the extension
# packed for each with its own alone and published to the VS Code
# Marketplace; then the commit and the tag pushed, and a GitHub release with
# the binaries, for `wc3 mcp` without the extension. Until the Marketplace
# is asked to publish, a failure puts the version back as it was. The
# marketplace page is extension/MARKETPLACE.md (its pictures from GitHub,
# extension/images/screens). The Marketplace's token: `vsce login warraft`.

cd "$(dirname "${BASH_SOURCE[0]}")/.."
die() { echo "❌ $*" >&2; exit 1; }
for c in vsce gh jq cargo unzip; do command -v "$c" >/dev/null || die "Missing: $c"; done

[[ "$(git branch --show-current)" == main ]] || die "not on main"
git fetch --quiet origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || die "main differs from GitHub's: pull or push first"
CHANGED="$(git status --porcelain --untracked-files=no | grep -v ' [a-z]*/Cargo\.lock$' || true)"
[[ -z "$CHANGED" ]] || die "uncommitted changes:"$'\n'"$CHANGED"
for f in UjAPI.dll UjAPI.mpq Modules/AngelScript.dll; do [[ -f "../UjAPI/UjAPIFiles/$f" ]] || die "no ../UjAPI/UjAPIFiles/$f"; done
gh auth status >/dev/null 2>&1 || die "gh isn't logged in: gh auth login"
vsce verify-pat warraft >/dev/null 2>&1 || die "the Marketplace's token is missing or out of date: vsce login warraft"

# What it's built from is on GitHub: the other crates too.
cargo metadata --format-version 1 --manifest-path cli/Cargo.toml </dev/null \
  | jq -r '.packages[] | select(.source == null) | .manifest_path' \
  | while read -r manifest; do git -C "$(dirname "$manifest")" rev-parse --show-toplevel; done | sort -u \
  | while read -r repo; do
      [[ "$repo" != "$PWD" ]] || continue
      [[ -z "$(git -C "$repo" status --porcelain --untracked-files=no | grep -v 'Cargo\.lock$' || true)" ]] || die "$repo has uncommitted changes"
      [[ -z "$(git -C "$repo" log --oneline '@{upstream}..HEAD')" ]] || die "$repo isn't pushed"
    done

VERSION="$(jq -r .version extension/package.json | awk -F. -v OFS=. '{$3 += 1; print}')"
TAG="v$VERSION"
! git rev-parse -q --verify "refs/tags/$TAG" >/dev/null || die "$TAG exists"
NEW="$(jq --arg v "$VERSION" '.version = $v' extension/package.json)"
echo "$NEW" > extension/package.json
git commit --quiet -m "$TAG" -- extension/package.json cli/Cargo.lock
git tag "$TAG"

WORK="$(mktemp -d)"
PUBLISHING=0
undo() {
  local code=$?
  if [[ $code != 0 && $PUBLISHING == 0 ]]; then
    git tag -d "$TAG" >/dev/null
    git reset --quiet --mixed HEAD~1
    git checkout --quiet -- extension/package.json
    echo "❌ $TAG not published: the version is as it was" >&2
  fi
  rm -rf "$WORK"
}
trap undo EXIT

server/build.sh
[[ "$(extension/bin/wc3-macos version)" == "wc3 $VERSION ($(git rev-parse --short HEAD))" ]] || die "the binary says $(extension/bin/wc3-macos version)"

# A package per system (VS Code downloads the one for its own), from the
# commit's files.
git archive HEAD extension | tar -x -C "$WORK"
mkdir "$WORK/packages" "$WORK/extension/bin"
# UjAPI for `[test] ujapi=1` (its author agreed): not in git, taken from
# beside the repo. Without these lines the extension goes without it.
mkdir -p "$WORK/extension/ujapi/Modules"
cp ../UjAPI/UjAPIFiles/UjAPI.dll ../UjAPI/UjAPIFiles/UjAPI.mpq "$WORK/extension/ujapi/"
cp ../UjAPI/UjAPIFiles/Modules/AngelScript.dll "$WORK/extension/ujapi/Modules/"
pack() {
  # $1 = VS Code's name of the system, $2 = its binary, $3 = its name there
  find "$WORK/extension/bin" -type f -delete
  install -m 755 "extension/bin/$2" "$WORK/extension/bin/$3"
  (cd "$WORK/extension" && vsce package --readme-path MARKETPLACE.md --target "$1" --out "$WORK/packages/wc3-$1.vsix")
  [[ "$(unzip -Z1 "$WORK/packages/wc3-$1.vsix" 'extension/bin/*')" == "extension/bin/$3" ]] || die "$1: not its binary alone"
}
pack darwin-arm64 wc3-macos wc3-macos
pack darwin-x64 wc3-macos wc3-macos
pack linux-x64 wc3-linux wc3-linux
pack linux-arm64 wc3-linux-arm64 wc3-linux
pack win32-x64 wc3-windows.exe wc3-windows.exe
# Windows 11 on ARM runs the x64 one.
pack win32-arm64 wc3-windows.exe wc3-windows.exe

echo "🚀 Publishing ${TAG}"
PUBLISHING=1
git push --quiet origin main "$TAG"
vsce publish --skip-duplicate --packagePath "$WORK"/packages/*.vsix
gh release create "$TAG" extension/bin/wc3-{macos,linux,linux-arm64,windows.exe} --verify-tag --title "$TAG" \
  --notes "\`wc3\` $VERSION, one binary per system: \`wc3 mcp\` is the MCP server (stdio), \`wc3 server\` the language backend, \`wc3 run\` the game (Warcraft III 1.26a by wc3-run). macOS (universal): \`wc3-macos\`, Linux (glibc 2.28 or newer): \`wc3-linux\` (x86-64), \`wc3-linux-arm64\`, Windows (x86-64, on ARM too): \`wc3-windows.exe\`."
echo "✅ Published $TAG (the Marketplace shows it after its own check, minutes later)"
