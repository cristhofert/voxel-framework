# Verify report — `visor-hud-mode`

Run on 2026-12-14 in `.claude/worktrees/issue-194`:

- `cargo fmt`: applied.
- `cargo clippy --all-features --all-targets -- -D warnings`: clean.
- `cargo clippy --no-default-features --all-targets -- -D warnings`: clean.
- `cargo test --all-features --lib --tests`: 1087 lib + 21 integration passed.
- `cargo test --no-default-features --lib --tests`: 783 lib + 21 integration passed.
- `cargo doc --no-deps --all-features`: one warning, `src/ui/hud.rs:1203`
  (redundant explicit link target). Existed before this change.
- `cargo test --doc --all-features visor -- --test-threads=1`: 2 passed.

Scenarios → tests (`src/ui/visor.rs` unless noted):
flat/default identity → `flat_mode_and_default_visor_change_nothing`;
clamping → `out_of_range_values_are_clamped_and_non_finite_ones_fall_back`;
partial data → `partial_data_takes_the_defaults`;
curve → `curve_raises_or_lowers_the_ends_and_turns_them_apart`;
tilt → `tilt_leans_the_hotbar_around_its_bottom_edge`;
side tilt → `side_tilt_keeps_the_outer_edge_and_mirrors_the_sides`;
runtime → `runtime_changes_apply_on_the_next_frame`;
pointer → `the_pointer_hits_each_slot_where_it_is_drawn`;
setting → `a_setting_drives_its_parameter_only_in_visor_mode`;
backdrop → `backdrop_alpha_replaces_side_panel_alpha_and_restores_it`;
zones/gap → `src/ui/hotbar.rs`, `src/ui/hud.rs`, `src/ui/mod.rs` tests;
`ui_list` rect → `ui_list_reports_the_box_of_a_node_as_drawn` (runtime.rs).

The visor tests run the visor systems on hand-built nodes and reset the
flat transform the way `ui_layout_system` does each frame. They do not run
Bevy's layout.

- `scripts/check-examples.sh`: no errors.

## Screenshots

`visual_check` with `--features automation`, script
`examples/automation/visual_check_visor.json`, flag `--hud-panels` (a text
panel and a bar on the left, two text lines on the right), window 1280×720,
scale factor 1, Linux X11. The script waits for the world, picks up an item
(a pickup notification at the top right), selects slot 5, takes a screenshot
and `ui_list`, then presses `V` (visor ↔ flat) and takes both again. All five
runs reported `ok: true`. PNGs in `docs/verification/visor-hud/`.

| Run | Flags | What is drawn |
|---|---|---|
| `flat.png` | none | The HUD as it always was: 9 slots in a straight row, the label "Iron Ore" above, the left panel (text, bar, text) and the right panel (two lines), the notification "+1 Rock Fragment" at the top right. |
| `default.png` | `--visor` | Looks the same as flat. The `ui_list` rects of all 33 listed elements equal the flat ones. The PNG bytes differ, but so does the animated starfield from one run to the next. |
| `moto.png` | `--visor --visor-curve -0.5 --visor-gap 0.12 --visor-side 16` | The row bends down at the ends. Each slot is turned to follow the arc; the selected centre slot and the label do not move. The gaps are wider (6 px). The left and right panels lean towards the centre and the notification is slanted. All text, the slot counts included, reads cleanly at 1280×720. |
| `extreme.png` | `--visor-tilt 60 --visor-curve 1 --visor-side 45 --visor-perspective 0.5 --visor-backdrop 0.2` | The row arcs upwards, leans back, and its slots shrink towards the top. The side text is strongly slanted but still legible. The bar shows a visible step between its track and its fill, because each node is approximated at its own centre. |
| `forward.png` | `--visor-tilt -30 --visor-curve -1 --visor-gap 0.4` | The row leans towards the eye: the label is wider and the end slots are larger. |

After `V`, the `ui_list` of `moto` equals the flat one: the runtime switch
takes effect on the next frame and nothing accumulates.

Findings:

- **Negative curves can push the end slots off screen.** The formula of the
  issue lowers the ends by `|curve| × slot size`. With 50 px slots and the
  fixed 16 px bottom margin, the end slots cross the bottom edge below about
  −0.32. At the motorcycle value (−0.5) they lose about 9 px at the bottom,
  and `forward` (−1) loses more. The text stays readable at −0.5, so the
  documented range is not narrowed. This is documented in the README.
- At the extreme values the piecewise approximation shows: a parent and a
  child of very different size (a bar's track and its fill) no longer line
  up exactly. Not visible at the motorcycle values.

## Not checked

- Mouse clicks on slots: the slots have no click handling (owner's
  decision). Hit-testing is checked by the unit test with Bevy's
  `ComputedNode::contains_point`, not with a real pointer.
- Other resolutions and scale factors, and motion: one frame per run.
- CI: see the pull request.
