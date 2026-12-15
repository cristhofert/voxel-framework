# Verify report — `visor-placement-and-smooth-edges`

Run on 2026-12-14 in `.claude/worktrees/issue-229`, base `be30c0d`:

- `cargo fmt --check`: clean.
- `cargo clippy --all-features --all-targets -- -D warnings`: clean.
- `cargo clippy --no-default-features --all-targets -- -D warnings`: clean.
- `cargo test --all-features --lib --tests`: 1215 lib (+8), 5 headless,
  21 integration (+1 ignored), 4 module_cycles, 3 prelude passed.
- `cargo test --no-default-features --lib --tests`: 859 lib, 5, 18 (+1
  ignored), 4, 3 passed.
- `RUSTDOCFLAGS=-D warnings cargo doc --no-deps --all-features`: clean.
- `cargo test --doc --all-features -- Hotbar Visor visor --test-threads=1`:
  8 passed (includes the new `HotbarPlacement` example). The full doctest
  suite was not run.
- `scripts/check-examples.sh`: no errors.

The new tests were written together with the code; they were not run
against the old code first.

Scenarios → tests:
raised hotbar, default and invalid values →
`placement_moves_the_hotbar_up_and_follows_runtime_changes`,
`placement_inserted_before_startup_is_used_at_spawn` (`src/ui/hotbar.rs`);
only nodes in perspective → `the_nodes_drawn_in_perspective_are_recorded_for_smoothing`
(`src/ui/visor.rs`); same shape inside the quad →
`a_grown_background_keeps_its_shape_inside_a_larger_quad`; border strips →
`border_strips_cover_the_ring_once`, `only_flagged_sides_get_a_strip`;
margin and selection → `the_margin_is_one_screen_pixel`,
`only_turned_or_scaled_transforms_need_smoothing`
(`src/ui/visor_smoothing.rs`).

The render-world rewrite and the atlas sampler switch have no automated
test: they need a GPU. They were checked with screenshots.

## Screenshots

`visual_check --features asteroid,automation -- --hud-panels --visor
--visor-curve -0.3 --visor-gap 0.06 --visor-side 16` (the issue's values;
9 slots, as `visual_check` has), window 1280×720, scale factor 1, Linux
X11. Script: wait for the world, look at the sky, select slot 5,
screenshot, `V` to flat, screenshot.

- **Before** (base code, default sampler): the outer edges of the turned
  end slots are stair-stepped (pixels cut at 50 % or more, then none); text
  is smooth, because the default sampler is linear.
- **Before, `--nearest-images`** (code of this change with the atlas system
  disabled, as a pixel-art game sees the base): turned text steps
  ("Second line of text" baseline, the slot counts). This confirms the
  cause of the text stairs.
- **After, `--nearest-images --hotbar-bottom 80`**: slot outlines and
  fills have blended edges along their whole length; text is smooth in
  both side panels and on the slot counts; the hotbar sits 64 px higher
  with the label above it; the bar in the left panel is blended. No seam is
  visible at the slot corners at 1:1 zoom; under 4× zoom the corner pixels
  match the edges.
- **Flat mode, before vs after**: the side-panel band (y 250–450) is
  identical pixel for pixel, although the after run used nearest sampling.

Not checked: other resolutions and scale factors; `hotbar_tilt_deg` other
than 0; a 14-slot bar; borders with rounded corners and textured icons
(left to Bevy by design); the game itself.
