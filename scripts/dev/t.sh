#!/usr/bin/env bash
# Development cycle: one capped cargo run, output in ./t.log.
#
# Usage (from the worktree to build):
#   scripts/dev/t.sh <cargo args...>       e.g. scripts/dev/t.sh test -- --test-threads=1
#   T_STATIC=1 scripts/dev/t.sh test       without dynamic linking
#
# build/check/test/run/clippy/bench link Bevy as a shared library
# (bevy/dynamic_linking): test binaries shrink from ~550 MB to under 80 MB,
# which cuts linking and disk writes. verify.sh and publish.sh never use it,
# so the run before a push matches CI. Settings: see scripts/dev/lib.sh.

source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"

args=("$@")
case "${1:-}" in
  build|check|test|run|clippy|bench)
    if [ -z "${T_STATIC:-}" ]; then
      args=("$1" --features bevy/dynamic_linking "${@:2}")
      # Doctest binaries link std dynamically under dynamic_linking, and cargo
      # does not put the toolchain's libstd-*.so on their library path.
      host=$(rustc -vV | sed -n 's/^host: //p')
      export LD_LIBRARY_PATH="$(rustc --print sysroot)/lib/rustlib/$host/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    fi ;;
esac
dev_capped cargo "${args[@]}" > t.log 2>&1; echo "EXIT=$?" >> t.log
