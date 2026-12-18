#!/usr/bin/env bash
# Keeps the shared build directory from growing without bound, with
# cargo-sweep (`cargo install --locked cargo-sweep`).
#
# Usage (from the main checkout or any worktree):
#   scripts/dev/sweep.sh             clean
#   scripts/dev/sweep.sh --dry-run   only report what would be removed
#
# Two passes over $CARGO_TARGET_DIR (default: the main checkout's target/,
# see scripts/dev/lib.sh):
#   1. remove what was built by toolchains rustup no longer has installed;
#   2. remove the oldest artifacts until the directory is under
#      $SWEEP_MAXSIZE (default 18GB, about twice a full t.sh + verify.sh
#      cycle). A recent cycle stays, so the next build is not cold.
#
# Refuses to run while any cargo process is alive: deleting artifacts under
# a running build breaks it, and the target is shared by every worktree.

set -uo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
SWEEP_MAXSIZE="${SWEEP_MAXSIZE:-18GB}"

dry=()
case "${1:-}" in
  "") ;;
  -d|--dry-run) dry=(--dry-run) ;;
  *) echo "usage: $0 [--dry-run]" >&2; exit 2 ;;
esac

if ! command -v cargo-sweep >/dev/null; then
  echo "cargo-sweep is not installed: cargo install --locked cargo-sweep" >&2
  exit 1
fi
if running=$(pgrep -a -x cargo); then
  echo "refusing to sweep: cargo is running" >&2
  echo "$running" >&2
  exit 1
fi
if [ ! -d "$CARGO_TARGET_DIR" ]; then
  echo "nothing to sweep: $CARGO_TARGET_DIR does not exist"
  exit 0
fi

echo "target: $CARGO_TARGET_DIR ($(du -sh -- "$CARGO_TARGET_DIR" | cut -f1) before)"
cd -- "$dev_main_checkout" || exit 1
cargo sweep "${dry[@]}" --installed . || exit $?
cargo sweep "${dry[@]}" --maxsize "$SWEEP_MAXSIZE" . || exit $?
echo "target: $(du -sh -- "$CARGO_TARGET_DIR" | cut -f1) after"
