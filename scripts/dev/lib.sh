# Shared setup for the scripts in scripts/dev/. Source it; do not run it.
#
# Every setting has a default and can be overridden from the environment:
#   CARGO_TARGET_DIR  build directory. Default: target/ of the main checkout,
#                     shared by every worktree of the repository, so the
#                     dependencies are compiled once.
#   DEV_MEMORY_MAX    memory cap for each cargo run, through
#                     `systemd-run --user --scope -p MemoryMax=...`.
#                     Default: 4500M. Empty or 0 runs cargo without a cap, as
#                     does a machine without systemd-run.

# Main checkout: the parent of the common .git directory, the same for every
# worktree of the repository.
dev_main_checkout=$(dirname -- "$(git rev-parse --path-format=absolute --git-common-dir)")
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$dev_main_checkout/target}"
DEV_MEMORY_MAX="${DEV_MEMORY_MAX-4500M}"

# Runs its arguments (a command, not a shell function) under the memory
# cap when one applies.
dev_capped() {
    if [ -n "$DEV_MEMORY_MAX" ] && [ "$DEV_MEMORY_MAX" != 0 ] && command -v systemd-run >/dev/null; then
        systemd-run --user --scope -q -p MemoryMax="$DEV_MEMORY_MAX" "$@"
    else
        "$@"
    fi
}
