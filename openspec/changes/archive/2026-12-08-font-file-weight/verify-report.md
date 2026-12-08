# Verification — 2026-12-08

## Commands

Run in the worktree of the change, after touching the sources.

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 1002 passed, 0 failed |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc ui:: -- --test-threads=1` | 26 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass, no warnings |

Clippy is not installed on this machine; the CI runs it. `--all-features`
and the MSRV lane are left to the CI.

## Tests that failed first

With `font_file_weight` returning `None` and the weight system not wired,
the six tests of `ui::fonts::weight_tests` failed:

- `the_weight_is_read_from_the_file`
- `framework_text_takes_the_weight_of_its_file_and_game_text_keeps_its_own`
- `the_weight_follows_a_font_that_loads_later`
- `the_weight_follows_a_changed_font_and_a_reloaded_file`
- `a_font_swapped_through_ui_fonts_gets_its_weight_in_the_same_frame`
- `the_text_pipeline_draws_a_bold_file_in_its_own_face_with_its_weight`

The four tests that check the marker on the text of each plugin passed in
that state, because the markers were already added; they guard against a
spawn site losing it.

## Reproduction without a window

`the_text_pipeline_draws_a_bold_file_in_its_own_face_with_its_weight` lays
text out with Bevy's own `TextPipeline::update_buffer`. The fonts are the
embedded NotoSans: one copy with weight class 700 and the family renamed to
`Noto Sanz` (not in the fallback lists), one unchanged (`Noto Sans`, 400,
first entry of the Linux common fallback list), used by a first text. On
Linux the test asserts that with the default weight the bold text is laid
out in `Noto Sans` (the bug), and that with the weight read from the file it
is laid out in `Noto Sanz`. The first assertion is Linux-only because the
fallback lists of cosmic-text depend on the platform.

## Looked at in a window

`basic_world` with the `automation` feature and
`examples/automation/pause_menu.json`, with a temporary `Startup` system
inserting `UiFonts::new(DejaVu Serif Bold, DejaVu Sans Mono)`; the fonts were
copied into `assets/` for the run. Neither the system nor the fonts are part
of the change. "Before" from a detached worktree on `origin/dev` (ffd4d2f),
"after" from this branch, same script. `report.json` was `ok: true` both
times.

- Before: `PAUSED` and `SETTINGS` in the mono face, the bug of the issue.
- After: `PAUSED` and `SETTINGS` in DejaVu Serif Bold. Buttons, labels and
  values in DejaVu Sans Mono at the same places as before; the arrows of the
  settings rows unchanged; the hotbar unchanged.

## Not checked

- The loading screen, the HUD, the hotbar text and the pickup notifications
  with a bold font in a window. They carry the same marker and run the same
  system, covered by the tests above.
- macOS and Windows, where the fallback lists differ; the fix does not
  depend on them, since the face is found before any fallback.
- A variable font and a font collection with different weights per face;
  the weight is read the way `fontdb` reads it for the face Bevy uses.
