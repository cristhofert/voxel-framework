# Verify report — `one-ui-color-space`

Date: 2026-12-13. Branch `claude/issue-200-one-color`, on `origin/dev`
00c7896.

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-features --all-targets -- -D warnings` | OK |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK |
| `cargo doc --no-deps --all-features` | OK |
| `cargo test --all-features --lib --tests` | 1074 + 21 passed (1 ignored, existing) |
| `cargo test --no-default-features --lib --tests` | 773 + 21 passed (1 ignored, existing) |
| `cargo test --doc --all-features ui:: -- --test-threads=1` | 26 passed |

The first doctest run failed to find the `voxel_framework` rlib in the
shared target dir (another session rebuilt it at the same time); the rerun
passed. No example source changed, so `scripts/check-examples.sh` was not
run.

## Scenarios and tests

| Scenario | Test |
|---|---|
| A HUD theme color is drawn as sRGB | `ui::hud::color_tests::a_theme_color_is_drawn_as_srgb` |
| A HUD override color is drawn as sRGB | `ui::hud::color_tests::an_override_color_is_drawn_as_srgb` |
| The same palette color looks the same in the HUD and the hotbar | `ui::hud::color_tests::one_palette_color_is_the_same_in_the_hud_and_the_hotbar` (`items`) |
| The default HUD keeps its look | `ui::hud::color_tests::the_default_theme_keeps_the_look_of_the_linear_defaults` |

The first three were written before the change and failed (the HUD drew
`LinearRgba` where `Srgba` was expected). The fourth passed before the change
by construction and kept passing after the default `foreground_color` was
converted; with the reading changed and the old default kept it would fail.
The other UI readers (loading screen, notifications, hotbar, crosshair)
already used `Color::srgba`; their existing tests are unchanged and pass.

## Looked at in a window

`ui_styling --features automation` with `examples/automation/ui_styling.json`:
exit 0, `ok: true`, 119 frames. `automation/hud.png`: the HUD text
"Sector 7 - 42 m" is drawn white, centered (540, 354, 216 × 29 from
`hud-ui.json`), with no background over the light sky, as the example asks
(theme text color white, override background transparent). Both are equal
in linear and sRGB, so nothing visible was expected to change. The world was
ready within a few frames, so the loading-screen screenshots also show the
HUD rather than the loading overlay; the loading screen reading did not
change.

## Not checked

- No before/after screenshot pair: no example draws a HUD color whose value
  differs between linear and sRGB (the only non-trivial default, the bar
  foreground, is not used by any example), so the visible change for games
  with custom HUD colors is covered by the tests only.
- The default bar foreground in a window; its equality with the old look is
  checked numerically (within 0.001 per channel).
