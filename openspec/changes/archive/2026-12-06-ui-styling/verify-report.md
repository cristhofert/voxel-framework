# Verification — 2026-12-06

## Commands

Run in the worktree of the change, on the code of this pull request.

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 969 passed, 0 failed (940 before the change) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc -- ui::` | 26 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass, no warnings |

The README is not compiled by the doctests of the crate. Its four new
snippets were compiled once through a temporary `include_str!` that is not
part of this change. Three also ran. The fourth ("Outlined buttons") builds
an app with `PauseMenuPlugin`, which needs the asset plugin, and panicked
when run; `.add_plugins(DefaultPlugins)` was added to it afterwards and that
last version was not compiled again.

## Tests and the breaks they catch

All 29 new tests were written with the code, so none failed first. To see
them fail, the code was broken on purpose and restored, in two runs:

- Nine breaks at once: the shadow not rewritten when the resource changes
  or is inserted late; the shadow not removed with the resource; primary and
  secondary buttons swapped; the border color not following the interaction;
  an outline of width zero drawn; the percentage not limited; the bar width
  ignored; the heading font size ignored; the progress line in the display
  font under a heading. 11 tests failed, at least the intended one for each.
  The breaks were applied together, so the run does not show which test
  catches which break alone.
- The shadow system not registered: the three tests that check the HUD, the
  hotbar and the notifications failed.

Five tests failed on their first run because of the tests themselves: every
Bevy node already has a transparent `BorderColor`, and the plugin test lacked
the asset plugin. The tests were corrected; the code was not changed.

## Looked at in a window

`basic_world` was run with the `automation` feature and temporary settings
that are not part of this change, and the screenshots were read:

- Loading screen with a heading, the format `"Charting the field...
  {percent}%"`, a status size of 16 and a bar of 30% by 2 pixels: the heading
  is on top, the progress line under it in a smaller size reads `100%`, and
  the bar is a thin line under both. Nothing overlaps.
- Pause menu with an outline of 2 pixels on the secondary buttons, a
  transparent fill and a corner radius of 6: `Settings` and `Quit` are drawn
  as rounded outlines with their text, `Resume` keeps its fill, and the three
  buttons keep the same size and alignment.
- Two lines of text of the example over the scene, one with `ShadowedText`
  and one without, with a magenta shadow of 3 pixels: only the marked line
  has the shadow, down and to the right.

## Not checked

- The shadow was seen on text of the example, not on the HUD, the hotbar or
  a notification: `basic_world` shows none of those texts. That the three
  carry the shadow is covered by tests only.
- The default shadow (black, 1 pixel) was not looked at over bright terrain,
  which is the case of the request.
- Hovered and pressed outlines were not looked at; a screenshot shows the
  idle state. They are covered by a test.
- The loading screen was captured at 100%: the example loads too fast to see
  an intermediate value or the title before the first update.
- The settings screen with outlines was captured but not read.
- `cargo test --all-features`, the MSRV lane and Windows: left to CI.
