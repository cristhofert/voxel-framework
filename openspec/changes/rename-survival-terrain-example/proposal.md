# Rename the `minetest` example to `survival_terrain`

Issue #178, finding C3 of the 2026-12-11 audit. The larger integration
example is named after an existing game: `examples/minetest.rs`,
`examples/minetest.toml`, `assets/minetest/`, `[[example]] name =
"minetest"` in `Cargo.toml`, its automation script and its save folder. The
framework does not name specific games.

Scope:

- `git mv` of the example, its TOML template, its assets folder and its
  automation script (`minetest_hud_behind_menu.json` →
  `survival_terrain_hud_behind_menu.json`) to `survival_terrain`.
- `[[example]]` in `Cargo.toml`, the asset paths and the world name inside
  the example, the texture generator script, the `world/config.rs` tests
  that embed the TOML, and every living doc that names the example (README,
  AGENTS.md, CONTRIBUTING.md, `llms.txt`, `docs/automation.md`,
  `assets/CREDITS.md`, `examples/basic_world.md`).
- No other edit to the example: it is a pure rename, so the many open
  branches that touch the example rebase easily.
- Out of scope: dated records (`CHANGELOG.md` released sections,
  `docs/verification/*`, `openspec/changes/**` of other changes and the
  archive) keep the name they had when written.
- Rustdoc of `src/voxel.rs` (`DefaultTerrainVoxel`) and `src/player/mod.rs`
  (`PlayerMode::Grounded`, `MOUSE_SCALE`, `Player::sensitivity`) that named
  games as a style reference is reworded without them, on request of the
  repository owner. Other modules that still name a game in rustdoc
  (`fragments`, `items`, `mobs`, `settings`) are not touched.

Affected modules: no library behavior changes; `src/world/config.rs` tests,
rustdoc in `src/voxel.rs` and `src/player/mod.rs`.

Consumer impact:

- No public API change. Games do not depend on examples.
- `cargo run --example minetest` becomes `cargo run --example
  survival_terrain`.
- The example saves in `worlds/survival_terrain/` instead of
  `worlds/minetest/`: an existing `worlds/minetest/` save is not loaded any
  more (delete it, or rename the folder to keep it).

Rollback: revert the commit; the save folder name returns with it.
