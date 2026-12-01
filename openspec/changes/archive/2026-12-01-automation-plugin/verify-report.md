# Verify report

Run locally on 2026-12-01, step by step with `CARGO_BUILD_JOBS=1`, each check
with and without the `automation` feature.

| Check | Default features | With `automation` |
|---|---|---|
| `cargo fmt --check` | pass | n/a |
| `cargo test --lib` | 574 passed | 601 passed |
| `cargo test --test integration_tests` | 21 passed, 1 ignored | n/a |
| `cargo test --doc -- automation` | n/a | 2 passed |
| `cargo doc --no-deps --lib` | pass | pass |
| `cargo check --examples` | pass | pass |
| `cargo check --lib --no-default-features` | pass | pass |

Not run locally, left to CI: `--all-features` tests, the full doctest suite,
`cargo test --examples`, and the MSRV 1.89 lane.

The 28 automation tests were written with the code, not before it. They were
seen failing once for a real reason in the test setup (UI nodes are not
visible without visibility propagation) and were fixed there.

Found by this verification and fixed:

- The runtime used Bevy's `info!` / `error!` macros. Tests and examples
  compiled, because their Bevy has logging enabled, but `cargo doc` with the
  feature and `--no-default-features --features automation` did not. The
  messages now go to stderr with the crate's `voxel-framework:` prefix, like
  the rest of the crate.

## Demonstration in a real window

`cargo run --example basic_world --features automation -- --automation
examples/automation/pause_menu.json`, on the maintainer's machine. The run
needed no input, exited by itself with status 0, and `report.json` shows 13
steps ok in 87 frames. The three screenshots were opened and read:

- `world.png`: starfield, a small asteroid in the centre, the edge of a large
  one at the lower right, the nine-slot hotbar at the bottom.
- `pause-menu.png`: the title "PAUSED" and three stacked buttons, "Resume",
  "Settings", "Quit", centred over the dimmed scene.
- `settings-menu.png`: "SETTINGS", four rows (Field of View 90°, SFX Volume
  100%, Render Distance 10 chunks, Sensitivity 100%) with an arrow on each
  side of the value, and a "< Back" button.

`pause-menu-ui.json` listed the three buttons with their rectangles
(280 × 52 logical pixels at x = 500, y = 321 / 387 / 453).

Two things the first demo run showed:

- The script waited for a button called "Back"; the framework labels it
  "< Back". The step timed out and the report named it. Text is a fragile
  handle, as the design says.
- That failed run still exited with status 0, because the example discarded
  the value of `App::run`. The example now returns it, and the docs say a
  game must do the same.

Remote mode was exercised against a running example started with
`--automation-remote 15702`: the listening socket was `127.0.0.1:15702` only;
`voxel.status`, `voxel.ui_list` and `voxel.run` (key, screenshot, quit)
worked; a `wait_frames` step was rejected with invalid params; Bevy's built-in
`world.query` returned the camera transform.

## Observed, not part of this change

In `settings-menu.png` the value "10 chunks" wraps onto two lines, which makes
that row taller and misaligns its arrows with the other rows.

## Not verified

- Behavior on a machine without a display or GPU (screenshots cannot work
  there; the rest was not tried).
- Camera commands in a real window; they are covered by tests only.
- A game other than the bundled example.

## Isolation

Outside `src/automation/` the change edits `Cargo.toml` (feature),
`src/lib.rs`, `src/prelude.rs`, `src/plugin_category.rs` (wiring),
`examples/basic_world.rs` (its own flags, returning `AppExit`), `.gitignore`
(the output directory) and documentation. No UI, player, menu or world module
was modified.
