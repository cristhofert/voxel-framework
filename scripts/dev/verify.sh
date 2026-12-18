#!/usr/bin/env bash
# Check before a push: format, library and integration tests, doctests,
# examples and the library without default features. Output in
# ./integration.log, ending with ALL_DONE.
#
# Usage (from the worktree to check):
#   scripts/dev/verify.sh [doc-filter]
#
# Deliberately WITHOUT bevy/dynamic_linking: static, as in CI. Do not add the
# feature here; t.sh is the fast development cycle. The whole run shares one
# memory cap. Settings: see scripts/dev/lib.sh.

source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
if [ -z "${DEV_CAPPED:-}" ]; then
  export DEV_CAPPED=1
  dev_capped "$0" "$@"; exit
fi

{
  cargo fmt --check && echo FMT_OK || echo FMT_FAIL
  cargo test --lib -- --test-threads=2 2>&1 | grep -v '^test .* ok$' | tail -60 \
  && cargo test --test integration_tests 2>&1 | tail -6 \
  && cargo test --doc "${1:-}" -- --test-threads=1 2>&1 | grep -v ' ok$' | tail -30 \
  && cargo check --examples 2>&1 | grep -A12 '^warning\|^error' | head -80
  cargo check --examples 2>&1 | tail -1
  cargo check --lib --no-default-features 2>&1 | grep -A12 '^warning\|^error' | head -60
  cargo check --lib --no-default-features 2>&1 | tail -1
  echo ALL_DONE
} > integration.log 2>&1
