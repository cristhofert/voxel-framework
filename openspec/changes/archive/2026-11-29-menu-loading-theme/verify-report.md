# Verify report

Run locally on 2026-11-29, step by step with `CARGO_BUILD_JOBS=1`.

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 559 passed, 0 failed |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc -- ui` | 17 passed |
| `cargo doc --no-deps --lib` | pass, no warnings |
| `cargo check --examples` | pass |
| `cargo check --lib --no-default-features` | pass |

Not run locally, left to CI: `--all-features`, the full doctest suite,
`cargo test --examples`, and the MSRV 1.89 lane.

The code and its 14 tests were written without compiling and then compiled and
passed unchanged on the first run. The tests were therefore not observed
failing against the previous code; several of them could not have compiled
against it, since they use the new types.

Spec coverage: each of the 14 scenarios in `specs/ui/spec.md` has a test in
`src/ui/pause_menu.rs` or `src/ui/mod.rs`. Not covered by tests: that the
plugins' `init_resource` calls keep a theme inserted earlier
(`PauseMenuPlugin::build` needs asset infrastructure), and changing the theme
while a menu is open.

Not verified: anything rendered. The menus now have a panel node between the
overlay and their content. That the default look is unchanged follows from the
layout rules (the panel is transparent, auto-sized, unpadded and repeats the
overlay's centered column), but it has not been seen in a window.

Known limits: the theme is read when a menu is spawned and when a button's
interaction changes, so edits made while a menu is open apply only to newly
spawned menus and to buttons the pointer touches; `corner_radius` does not
apply to the loading bar; fonts are out of scope (request #37).
