# Verify report — `block-engine-view`

Date: 2026-12-13. Branch `claude/issue-179-registries`, on top of `dev` at
`002bca8`.

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features -- -D warnings` | OK |
| `cargo check --all-targets` | OK |
| `scripts/check-examples.sh` | OK |
| `cargo test --lib --all-features content::` | 41 passed, 0 failed |
| `cargo test --doc --all-features content -- --test-threads=1` | 2 passed |
| `cargo run --example content_definitions` | runs; "Dream Glass" now reports the engine properties of `Water` |

The commands ran before the rebase onto `002bca8`, which only brought
`CONTRACT.md` and its links (no Rust change).

## Scenario and test

| Scenario | Test |
|---|---|
| Engine properties come from the voxel type: Definition of a voxel | `content::tests::engine_properties_and_snapshot_come_from_the_voxel_type` |

This test passes before and after: the change removes API, so the failing
"test" before the change is the compiler (the removed setter, `new` and
`empty` no longer exist; no caller is left in the crate or its examples).
The test protects the invariant from coming back.

## Not checked

- Downstream code that called the removed API: covered by the migration
  note only.
