# Verification — 2026-12-08

## Commands

Run in the worktree of the change, after touching the sources (the build
directory is shared between worktrees).

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 1023 passed, 0 failed (2 new) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc world::config -- --test-threads=1` | 6 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass |

## Tests that failed first

Both tests were written before the code. With the field and the old TOML
files in place:

- `example_configurations_parse_without_an_example_key` failed with
  "examples/basic_world.toml still sets `example`".
- `an_old_example_key_is_ignored` passed, as expected: the key was read into
  the field then. It describes behavior that must keep holding once the field
  is gone, and it still passes after the removal.

## Scenarios

| Scenario | Test |
|---|---|
| Old world.toml with an example key | `an_old_example_key_is_ignored` |
| Example configurations | `example_configurations_parse_without_an_example_key` |

"`WorldConfig` MUST NOT have an `example` field" is checked by the compiler:
`grep` finds no other reader in `src/`, `examples/` or `tests/`, and
`cargo check --examples` passes.

## Not checked

- Nothing is drawn by this change; no window was opened.
- Clippy (not installed for the local toolchain), the MSRV lane and
  `--all-features`; left to CI.
- Downstream games: a game that reads `config.example` stops compiling, as
  stated in the changelog.
