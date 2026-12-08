# Verification — 2026-12-08

## Commands

Run in the worktree of the change, on the code of this pull request, after
touching the sources (the build directory is shared between worktrees).

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 995 passed, 0 failed (4 new) |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc ui:: -- --test-threads=1` | 26 passed |
| `cargo check --examples` | pass, no warnings |
| `cargo check --lib --no-default-features` | pass, no warnings |

## Tests that failed first

The four tests were written before the code. Two failed in that state, each
with `Inherited` where `Hidden` was expected:

- `crosshair_is_hidden_while_the_pause_menu_is_open`
- `redrawn_crosshair_stays_hidden_while_the_menu_is_open`

The other two describe behavior that already held and must keep holding:

- `without_a_pause_menu_the_crosshair_visibility_is_left_to_the_game`
- `while_playing_the_visibility_set_by_the_game_is_kept`

## Scenarios

| Scenario | Test |
|---|---|
| Menu opened and closed | `crosshair_is_hidden_while_the_pause_menu_is_open` |
| Redraw while the menu is open | `redrawn_crosshair_stays_hidden_while_the_menu_is_open` |
| No pause menu | `without_a_pause_menu_the_crosshair_visibility_is_left_to_the_game` |
| Game visibility while playing | `while_playing_the_visibility_set_by_the_game_is_kept` |

## Looked at in a window

`basic_world` with `--features automation`, 1280×720, NVIDIA GTX 1050 Ti,
Vulkan. Every run reported `ok: true`.

- Before (`src/ui/crosshair.rs` of `dev`), `examples/automation/pause_menu.json`:
  the white cross is at the center of the screen in the settings screen,
  between the SFX Volume and Render Distance rows, over the left value
  button; in the pause menu its lower arm shows in the gap between Resume and
  Settings. This confirms the issue.
- After, same script: no part of the crosshair is drawn in the pause menu or
  in the settings screen; the rows, buttons and titles are otherwise
  unchanged. The `world` screenshot before the menu opens still shows the
  crosshair.
- After, a temporary script (open the menu, activate Resume, wait 20
  frames): the crosshair is back at the center.

A first "after" run did not rebuild the example and showed the old
behavior; it was discarded and the run repeated after touching the sources,
with `Compiling voxel-framework` in its log. One run of the "before" pass
stopped earlier in `basic_world::assemble_texture_array` (an image with no
pixel data, a panic in the example's texture loading, unrelated to this
change); the repeated run passed.

## Not checked

- `minetest` and games with a theme that has an opaque panel; the change does
  not depend on the theme.
- A game that sets the visibility of the crosshair root itself, in a window;
  covered by the two tests above.
- The MSRV lane and `--all-features`; left to CI.
