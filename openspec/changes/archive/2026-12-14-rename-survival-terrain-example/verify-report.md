# Verify report — `rename-survival-terrain-example`

Date: 2026-12-13. Code: `origin/dev` at `00c7896` plus this change.

## Test first

The `world/config.rs` tests were pointed at `examples/survival_terrain.toml`
before the rename; `cargo test --lib example_configurations` failed to
compile (`couldn't read src/world/../../examples/survival_terrain.toml`).
After the `git mv` the four `world::config` tests pass.

## Checks

- `cargo fmt --check`: clean (after `cargo fmt` rewrapped one line of the
  example whose asset path got longer).
- `cargo clippy --all-features --all-targets -- -D warnings` and
  `cargo clippy --no-default-features --all-targets -- -D warnings`: clean.
- `cargo doc --no-deps --all-features`: builds; one warning, a redundant
  link target in `src/ui/hud.rs:1203`, already on `dev` and not touched here.
- `scripts/check-examples.sh`: exit 0, with the lane
  `[crafting,items,mobs]: --example survival_terrain`.
- `cargo test --all-features`: 1070 + 185 + 21 passed.
- `cargo test --no-default-features`: 770 + 149 + 21 passed.
- `cargo test --doc world::config -- --test-threads=1`: 6 passed.

## In a window

`worlds/survival_terrain` removed first, then:

```sh
cargo run --example survival_terrain --features automation -- \
    --automation examples/automation/survival_terrain_hud_behind_menu.json
```

Exit status 0, `automation/report.json` `ok: true` after 24 steps, no asset
load error in the log. The world was saved in `worlds/survival_terrain/`.

- `survival-terrain-hud-playing.png`: sand terrain drawn with its texture
  from `assets/survival_terrain/textures/` (no missing-texture color),
  crosshair in the centre, the example's "Looking at: nothing" label and its
  effect row (`H 27s`) in the top right corner, the 9-slot hotbar at the
  bottom.
- `survival-terrain-hud-paused.png`: the pause menu ("PAUSED", Resume,
  Settings, Quit) over the darkened terrain; the example's HUD is hidden
  behind it, as before the rename.

Not checked: the audio files under `assets/survival_terrain/audio/` were not
listened to; they load through the same renamed prefix as the textures. The
hotbar shows no icons for the seeded items, as on `dev` (noted in
`place-held-item`).

## Rustdoc follow-up

After rewording the rustdoc in `src/voxel.rs` and `src/player/mod.rs`:
`cargo fmt --check`, both clippy lanes and `cargo doc --no-deps
--all-features` clean (same pre-existing `hud.rs` warning);
`cargo test --doc voxel` 8 passed and `cargo test --doc player` 11 passed
(`--test-threads=1`).
