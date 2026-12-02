#!/usr/bin/env bash
# Bumps the version (patch, minor or major, default patch, or to the version given), then commits, tags and pushes it
# from main. The tag push starts the "Build and release" workflow, which publishes the release; run from that workflow,
# the same run builds and publishes it.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || { echo "release from main" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "commit or stash your changes first" >&2; exit 1; }
current=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
IFS=. read -r major minor patch <<< "$current"
case "${1:-patch}" in
  patch) version=$major.$minor.$((patch + 1)) ;;
  minor) version=$major.$((minor + 1)).0 ;;
  major) version=$((major + 1)).0.0 ;;
  *) version=$1 ;;
esac
git rev-parse -q --verify "refs/tags/v$version" >/dev/null && { echo "v$version is already tagged" >&2; exit 1; }
sed -i.bak "s/^version = \"$current\"$/version = \"$version\"/" Cargo.toml && rm Cargo.toml.bak
cargo update --workspace --quiet
git commit --quiet --all --message "Version $version"
git tag --annotate "v$version" --message "plaingram v$version"
git push --quiet origin main "v$version"
echo "Pushed v$version"
[ -z "${GITHUB_OUTPUT:-}" ] || echo "tag=v$version" >> "$GITHUB_OUTPUT"
