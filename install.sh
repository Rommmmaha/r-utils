#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$REPO_DIR"

DEST_DIR="${DEST_DIR:-$HOME/.local/bin}"

if ! command -v cargo >/dev/null; then
  echo "install.sh: cargo not found" >&2
  exit 1
fi
if ! command -v jq >/dev/null; then
  echo "install.sh: jq not found" >&2
  exit 1
fi

cargo build --release --workspace --locked

BINARY_NAMES=$(cargo metadata --format-version 1 --no-deps --locked \
  | jq -r '.packages[].targets[] | select(.kind[] | contains("bin")) | .name')
if [ -z "$BINARY_NAMES" ]; then
  echo "install.sh: no binaries found in workspace" >&2
  exit 1
fi

for bin in $BINARY_NAMES; do
  if [ ! -x "target/release/$bin" ]; then
    echo "install.sh: missing built binary target/release/$bin" >&2
    exit 1
  fi
done

mkdir -p "$DEST_DIR"
cleanup() {
  local tmp
  for tmp in "$DEST_DIR"/.*.tmp.$$; do
    if [ -e "$tmp" ]; then
      rm -f "$tmp"
    fi
  done
}
trap cleanup EXIT

for bin in $BINARY_NAMES; do
  tmp="$DEST_DIR/.$bin.tmp.$$"
  install -m 755 "target/release/$bin" "$tmp"
  mv -f "$tmp" "$DEST_DIR/$bin"
done

echo "[+] Installed $(echo "$BINARY_NAMES" | wc -w) binaries to $DEST_DIR"
