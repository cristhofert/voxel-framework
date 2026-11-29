# Verify report

Run locally on 2026-11-29, step by step with `CARGO_BUILD_JOBS=1`.

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 537 passed, 0 failed |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc -- items` | 15 passed |
| `cargo doc --no-deps --lib` | pass, no warnings |
| `cargo check --examples` | pass |
| `cargo check --lib --no-default-features` | pass |

Not run locally, left to CI: `--all-features`, the full doctest suite,
`cargo test --examples`, and the MSRV 1.89 lane.

Seven tests were added. Four of them (child layout and motion, shared assets
and custom presentation, lifetime, disabling) were seen failing before the
behavior was implemented; the other three (config validity, default layout,
plugin keeping an inserted config) passed from the start because they describe
the unchanged default.

Spec coverage: every scenario in `specs/items/spec.md` has a test in
`src/items/drop_visuals.rs`. "Fully collected" in the lifetime scenario is
covered through expiry only; both paths despawn the drop entity the same way.

Not verified: the motion in a real window. The tests check transforms, not
what is drawn.

Known limits: drops rendered before motion was enabled stay static; the axis
is the drop's local Y.
