# Optional idle motion for default drop visuals

Request #34: `DropVisualPlugin` shows static cubes. A game wants waiting drops
to spin slowly and bob so they read as collectible objects, without the
framework deciding any of the values.

Scope:

- `DropVisualConfig { spin_rad_per_sec, bob_amplitude, bob_period }`, a
  resource initialized by `DropVisualPlugin`; all zeros by default.
- `DropVisual`: marker component on the child entity that carries an animated
  drop's cube.
- Out of scope: other shapes or meshes, per-item motion, motion for drops that
  bring their own visual, a configurable axis.

Consumer impact: additive. With the default configuration nothing changes: the
visual stays on the drop entity. With motion enabled the cube is on a child
entity instead, so code that looks for `Mesh3d` on a drop to detect the default
visual must look at the `DropVisual` child. The accepted rule that the plugin
never moves drops still holds.

Affected modules: `src/items/drop_visuals.rs`, `src/prelude.rs`.

Rollback: revert the change, or leave the configuration at its default.

Substantial because it adds public types. SDD files are maintained directly
because the referenced SDD skills are not installed in this environment.
