#!/usr/bin/env bash
# Checks every example with exactly the features it declares in
# `required-features` (none for an example without that key), on top of
# `--no-default-features`. Catches an example that only compiles because the
# default features happen to enable what it uses.
#
# Examples that declare the same features are checked in one cargo run.
# Needs: cargo, jq.

set -Eeuo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_root"

# One line per example: "<sorted,features>|<name>". Not a tab: `read` drops
# a leading empty field when the separator is whitespace.
examples=$(cargo metadata --no-deps --format-version 1 \
    | jq -r '.packages[] | select(.name == "voxel-framework") | .targets[]
             | select(.kind | index("example"))
             | "\((.["required-features"] // []) | sort | join(","))|\(.name)"' \
    | sort)

if [[ -z $examples ]]; then
    printf 'error: no examples found\n' >&2
    exit 1
fi

status=0
while IFS= read -r features; do
    args=()
    while IFS='|' read -r f name; do
        [[ $f == "$features" ]] && args+=(--example "$name")
    done <<< "$examples"
    if (( ${#args[@]} == 0 )); then
        printf 'error: no example found for features [%s]\n' "$features" >&2
        exit 1
    fi
    printf '\n==> features [%s]: %s\n' "${features:-none}" "${args[*]}"
    if ! cargo check --no-default-features ${features:+--features "$features"} "${args[@]}"; then
        status=1
    fi
done < <(cut -d"|" -f1 <<< "$examples" | sort -u)

exit $status
