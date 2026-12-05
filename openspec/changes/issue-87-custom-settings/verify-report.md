# Verify report

## Checks run

- `cargo fmt --check`
- `cargo test --lib`: 915 passed
- integration tests: 21 passed, 1 ignored
- doctests matching `settings`: 3 passed
- `cargo check --examples`
- `cargo check --lib --no-default-features`

## Tests and the order they were written in

The tests of `src/settings/custom.rs`, of the `custom` object in
`src/settings.rs` and of the option rows in `src/ui/pause_menu.rs` were
written together with the code they cover and passed on their first run.
There was no separate failing run, because the API did not exist to compile
against.

## Looked at in a window

`examples/basic_world` with two options registered for the run only (a toggle
"Edge chamfer" and a stepper "UI scale"; the change to the example was not
kept), driven by the automation script of the pause menu plus a `ui_list`
step.

- The settings screen shows six rows: the four built-in ones, then "Edge
  chamfer" with `On` and "UI scale" with `1.00`, then the Back button.
- `ui_list`: the two new rows have the same label column (x 438, width 200),
  button positions (x 650 and 798, 44 by 44) and value column (x 706,
  width 80) as the built-in rows, and the same 58 px distance between rows.
- Nothing overlaps and no new text wraps. "10 chunks" in the built-in Render
  Distance row wraps to two lines, as it did before this change.

## Not checked

- No button of an option row was pressed in a window; presses are covered
  by unit tests that run the handler system.
- Saving and loading through `SettingsPlugin` ran only in tests with a
  temporary directory, not in a windowed session.
- A long list of options: the panel does not scroll, and no run measured how
  many rows fit.
