#!/bin/sh
# Prints the changes of the version in Cargo.toml from CHANGELOG.md, or only the
# version itself with --version.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)"$/\1/p' Cargo.toml)
if [ -z "$version" ]; then
  echo "Cargo.toml has no version like 1.2.3" >&2
  exit 1
fi
if [ "${1-}" = --version ]; then
  echo "$version"
  exit
fi

notes=$(awk -v heading="## $version" '
  /^## / { found = $0 == heading; next }
  found
' CHANGELOG.md)
if [ -z "$notes" ]; then
  echo "CHANGELOG.md has no changes under \"## $version\"" >&2
  exit 1
fi
echo "$notes"
