# Verification — 2026-12-06

## Commands

Run in the worktree of the change, on the code of this pull request.

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 987 passed, 0 failed (978 before the change) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc ui::` | 26 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass, no warnings |

The README is not compiled by the doctests of the crate. The snippet under
"Customizing the font", which this change corrects (it left out
`symbol_font`), was compiled and run once through a temporary `include_str!`
that is not part of this change. The two older snippets of "UI Fonts" are
fragments (`app`, `registry` come from nowhere) and do not compile alone;
they were not changed.

## Tests that failed first

The nine tests were written before the code. Six failed in that state, each
with the font of `PauseMenuConfig` where a font of `UiFonts` was expected:

- `ui_fonts_alone_set_the_title_and_the_text_of_the_menus`
- `the_embedded_menu_font_gives_way_to_ui_fonts`
- `a_menu_font_of_the_game_keeps_the_text_and_the_display_font_takes_the_titles`
- `a_text_font_without_a_display_font_is_used_for_the_titles_too`
- `a_display_font_without_a_text_font_changes_only_the_titles`
- `ui_fonts_removed_between_two_openings_give_the_menu_font_back`

Three passed from the start because they describe what must not change:
`without_ui_fonts_every_menu_text_uses_the_menu_font`,
`default_ui_fonts_change_nothing_in_the_menus` and
`ui_fonts_keep_the_size_and_color_of_the_titles_and_the_symbol_font`. None of
the three was seen failing.

## Scenarios and tests

| Scenario | Test |
|---|---|
| No shared fonts | `without_ui_fonts_every_menu_text_uses_the_menu_font`, `default_ui_fonts_change_nothing_in_the_menus` |
| Shared fonts alone | `ui_fonts_alone_set_the_title_and_the_text_of_the_menus` |
| Embedded menu font | `the_embedded_menu_font_gives_way_to_ui_fonts` |
| Menu font set by the game | `a_menu_font_of_the_game_keeps_the_text_and_the_display_font_takes_the_titles` |
| Only a text font | `a_text_font_without_a_display_font_is_used_for_the_titles_too` |
| Only a display font | `a_display_font_without_a_text_font_changes_only_the_titles` |
| Size, color and symbols | `ui_fonts_keep_the_size_and_color_of_the_titles_and_the_symbol_font` |
| Removed between two openings | `ui_fonts_removed_between_two_openings_give_the_menu_font_back` |

## Looked at in a window

`basic_world` with the `automation` feature, `examples/automation/pause_menu.json`
and a temporary `Startup` system that is not part of this change. Fonts were
DejaVu files copied into `assets/` for the run and removed.

- No `UiFonts`: both menus as before, all in the embedded NotoSans.
- `UiFonts::new(DejaVu Serif, DejaVu Sans Mono)` and nothing else: `PAUSED`
  in the serif face, the three buttons in the mono face. This is the embedded
  font giving way to `UiFonts::text` in a real app, where `load_default_font`
  ran.
- `UiFonts::new(DejaVu Serif Bold, DejaVu Sans Mono)` and a
  `PauseMenuConfig::font` of DejaVu Sans Bold: `PAUSED` and `SETTINGS` in the
  serif face; buttons, labels and values in the sans bold face; the arrows of
  the settings rows unchanged.

## Found and not explained

With `UiFonts::new(DejaVu Serif Bold, DejaVu Sans Mono)` and no other font,
`PAUSED` was drawn in the mono face. A temporary log in `menu_fonts` showed
that the title was spawned with the handle of the serif bold file, so the
helper is not the cause. Swapping the two files gave the mirror result: the
buttons, spawned with the serif bold file, were drawn in the mono face. With
the regular serif file, and with the bold serif file when a third font (sans
bold) was also loaded, the right face was drawn. It looks like the way the
text engine picks a face when the only file of a family is a bold one, but
that was not investigated. It would affect any text of the framework that
uses such a font, not only the menus.

## Not checked

- The settings screenshot of the second run (shared fonts alone) was looked
  at only in the run with the bold serif file, where the title shows the
  problem above.
- A text face without the glyphs of the menu labels.
- `--all-features`, the MSRV lane and Windows are left to CI.
