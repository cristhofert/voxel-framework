# Verify report

Run locally on 2026-11-29, step by step with `CARGO_BUILD_JOBS=1`.

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 545 passed, 0 failed |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc -- player` | 11 passed |
| `cargo doc --no-deps --lib` | pass, no warnings |
| `cargo check --examples` | pass |
| `cargo check --lib --no-default-features` | pass |

Not run locally, left to CI: `--all-features`, the full doctest suite,
`cargo test --examples`, and the MSRV 1.89 lane.

Eight tests were added. Three (slower acceleration, slower deceleration, the
impact report) were seen failing before the behavior existed. The other five
passed from the start: they pin the unchanged defaults or the absence of a
message, which the old code also satisfied.

Spec coverage: every scenario in `specs/player/spec.md` has a test in
`src/player/mod.rs`. The impact tests use free-flight mode; the grounded
landing path (vertical velocity included in the incoming velocity) is covered
by reading the code, not by a test.

Not verified: behavior in a real window, and a game reacting to the message.

Known limits: one player; the normal is the direction of the whole push-out;
the collision does not change the player's velocity.
