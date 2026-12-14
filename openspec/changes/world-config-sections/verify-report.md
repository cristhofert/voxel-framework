# Verify report — `world-config-sections`

Date: 2026-12-13, worktree `issue-185`, shared target dir (sources touched
before each run; test counts checked).

## Commands

| Command | Result |
|---|---|
| `cargo test --lib world::` before the change (new tests added) | does not compile: `WorldManifest::from_config` / `into_config` missing (expected failure) |
| `cargo test --lib world::` after | 148 passed |
| `cargo fmt --check` | ok |
| `cargo clippy --all-features --all-targets -- -D warnings` | ok |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | ok |
| `cargo doc --no-deps --all-features` | ok, no broken intra-doc links |
| `cargo test --all-features` | 1073 lib + 21 + 185 integration passed |
| `cargo test --no-default-features` | 780 lib + 21 + 151 integration passed |
| `cargo test --doc world::config -- --test-threads=1` | 6 passed |
| `cargo test --doc world::manifest -- --test-threads=1` | 1 passed |
| `scripts/check-examples.sh` | ok (each example with its `required-features`) |

`cargo test --no-default-features` now also runs the manifest tests: the
module no longer needs `crafting`.

## Scenarios

| Scenario | Test |
|---|---|
| Reopening a world restores its configuration | `world::manifest::tests::manifest_round_trip_restores_the_whole_config` |
| Only the contract fields are written | `world::manifest::tests::manifest_holds_only_the_contract_fields` |
| A version-1 manifest still reads | `world::manifest::tests::a_version_one_manifest_still_reads` |
| An old world.toml keeps parsing | `world::config::tests::old_presentation_sections_are_ignored` |
| The example configurations have no presentation sections | `world::config::tests::example_configurations_have_no_presentation_sections` |

The existing `startup_never_overwrites_existing_manifest` still covers the
"never overwrite" part of the first requirement.

## Not checked

- Nothing drawn changes (the removed sections were applied by no system),
  so no screenshots were taken.
- `basic_world` and `minetest` were type-checked, not run: the reopen of a
  saved world (second run restoring the asteroid radii) is covered by the
  round-trip test, not observed in a running example.
- MSRV 1.89 lane not run locally; CI runs it.
