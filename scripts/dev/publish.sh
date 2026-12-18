#!/usr/bin/env bash
# Publishes the crate: dry run, then the real publish. Follow
# docs/releasing.md; this only runs its publish step.
#
# Usage (from a clean worktree of the commit the release preflight
# validated):
#   scripts/dev/publish.sh [crate...]
#
# Each crate named is updated first with `cargo update -p <crate>`: the way
# out when `cargo publish --locked` refuses a yanked dependency. Check that
# nothing else changed in Cargo.lock.
#
# The log goes to $PUBLISH_LOG (default: .claude/worktrees/publish.log in
# the main checkout), never inside the worktree, which must stay clean for
# cargo publish. Never uses bevy/dynamic_linking. Settings: see
# scripts/dev/lib.sh.

source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
PUBLISH_LOG="${PUBLISH_LOG:-$dev_main_checkout/.claude/worktrees/publish.log}"
mkdir -p -- "$(dirname -- "$PUBLISH_LOG")"

{
  for crate in "$@"; do
    cargo update -p "$crate"; echo "UPDATE $crate=$?"
  done
  git status --short
  dev_capped cargo publish --dry-run --locked; d=$?; echo "DRYRUN=$d"
  [ "$d" = 0 ] || { echo PUBLISH=skipped; exit; }
  dev_capped cargo publish --locked; echo "PUBLISH=$?"
} > "$PUBLISH_LOG" 2>&1
