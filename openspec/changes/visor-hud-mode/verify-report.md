# Verify report — `visor-hud-mode` (in progress)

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

**Not done yet:**
- `scripts/check-examples.sh`.
- Screenshots with `visual_check_visor.json` (flat, default visor,
  motorcycle, extremes) and the 1280×720 readability check.
- CI.
