#!/usr/bin/env bash
# Determinism guard for generation and persistence (issue #123).
#
# Usage:
#   scripts/check-determinism.sh
#
# Fails when the source uses:
#   - OS randomness (thread_rng, rand::random, rand::rng, fastrand, OsRng)
#     anywhere in src/;
#   - the system clock (SystemTime::now, Instant::now) in code whose output
#     must be reproducible: generators, chunks, noise and the files written
#     to disk.
#
# Comment lines (//, ///, //!) are ignored, so documentation may name the
# forbidden calls. The rules and their rationale are in
# docs/multiplayer-readiness.md. Needs only bash and GNU grep: no build.

set -Euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_root"

# Paths whose results must be reproducible: the clock is forbidden there.
reproducible_paths=(
    src/generator
    src/chunk
    src/noise
    src/world/persistence.rs
    src/items/persistence.rs
    src/atomic_write.rs
)

random_pattern='\b(thread_rng|rand::random|rand::rng|fastrand|OsRng)\b'
clock_pattern='\b(SystemTime::now|Instant::now)\b'

failed=0

# Prints the matches of a pattern in the given paths, comment lines left out.
# Returns 0 when something was found.
find_uses() {
    local pattern=$1
    shift
    local existing=()
    local path
    for path in "$@"; do
        [[ -e $path ]] && existing+=("$path")
    done
    ((${#existing[@]})) || return 1
    grep -rnE --include='*.rs' "$pattern" "${existing[@]}" \
        | grep -vE '^[^:]+:[0-9]+:[[:space:]]*//' \
        | grep .
}

if find_uses "$random_pattern" src; then
    printf '\nerror: OS randomness in src/. Derive randomness from the world seed instead.\n\n' >&2
    failed=1
fi

if find_uses "$clock_pattern" "${reproducible_paths[@]}"; then
    printf '\nerror: system clock in generation or persistence code (%s).\n' "${reproducible_paths[*]}" >&2
    printf 'The clock is fine for FX and telemetry, never for reproducible results.\n\n' >&2
    failed=1
fi

if ((failed)); then
    printf 'See docs/multiplayer-readiness.md, "Invariants to preserve".\n' >&2
    exit 1
fi

printf 'Determinism guard passed.\n'
