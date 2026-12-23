#!/usr/bin/env bash
set -euo pipefail

# A release: the version in extension/package.json a patch up, committed
# (with cli/Cargo.lock, what it's built from), tagged v<version> and
# pushed; GitHub builds every system's binary and publishes the extension
# to the VS Code Marketplace and a GitHub release
# (../.github/workflows/release.yml). Waits for it and says where it is, or
# what failed. The marketplace page is extension/MARKETPLACE.md (its
# pictures from GitHub, extension/images/screens).

cd "$(dirname "${BASH_SOURCE[0]}")/.."
die() { echo "❌ $*" >&2; exit 1; }
for c in gh jq cargo; do command -v "$c" >/dev/null || die "Missing: $c"; done

[[ "$(git branch --show-current)" == main ]] || die "not on main"
git fetch --quiet origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || die "main differs from GitHub's: pull or push first"
CHANGED="$(git status --porcelain --untracked-files=no | grep -v ' [a-z]*/Cargo\.lock$' || true)"
[[ -z "$CHANGED" ]] || die "uncommitted changes:"$'\n'"$CHANGED"
gh secret list --json name -q '.[].name' | grep -qx VSCE_PAT || die "GitHub has no Marketplace token: gh secret set VSCE_PAT"

# GitHub builds with the other crates as GitHub has them.
cargo metadata --format-version 1 --manifest-path cli/Cargo.toml </dev/null 2>/dev/null \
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
git push --quiet origin main "$TAG"
echo "🚀 $TAG pushed; GitHub builds it"

# The release's run (it appears a little after the push).
for _ in $(seq 30); do
  ID="$(gh run list --workflow release.yml --branch "$TAG" --json databaseId -q '.[0].databaseId' 2>/dev/null || true)"
  [[ -z "$ID" ]] || break
  sleep 2
done
[[ -n "$ID" ]] || die "no release run for $TAG"
if gh run watch "$ID" --exit-status --interval 30 >/dev/null; then
  gh release view "$TAG" --json url,assets -q '.url, (.assets[] | "  " + .name)'
  echo "✅ Published $TAG"
else
  gh run view "$ID" --log-failed 2>/dev/null | tail -30 >&2
  die "the build failed: $(gh run view "$ID" --json url -q .url)"
fi
