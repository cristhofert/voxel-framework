# Design — `rename-survival-terrain-example`

No plugin, system order or generic-type change: only example, asset, script
and doc names move.

## Decisions

- **Name `survival_terrain`.** Proposed in the issue; it says what the
  example is (grounded terrain, gravity, health, mobs) without naming a game.
- **`git mv` for every renamed file and folder**, so history follows them
  and the other open branches that edit `examples/minetest.rs` rebase onto a
  rename instead of a delete plus add.
- **Inside the example only names change**: the world name passed to
  `load_world_config`, the `assets/survival_terrain/...` paths and the first
  line of the module doc, which named the game. Nothing else, to keep the
  diff a rename.
- **The save folder follows the world name** (`worlds/survival_terrain/`).
  No migration of an old `worlds/minetest/` save: it is an example, and the
  CHANGELOG says how to keep an old save.
- **Dated records are not rewritten.** Released CHANGELOG sections,
  verification reports and other SDD changes describe what was run at the
  time under the old name. The accepted spec changes through the delta at
  archive time.
- **Automation screenshot names** in the renamed script change prefix from
  `minetest-hud-` to `survival-terrain-hud-`.
