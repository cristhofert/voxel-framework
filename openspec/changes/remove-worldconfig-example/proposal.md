# Remove `WorldConfig::example`

Issue #158. `WorldConfig::example` is documented as "Which example game to
run when launched via `examples/voxel.rs`", with the values `"basic_world"`
and `"minetest"`. There is no `examples/voxel.rs`, and nothing in `src/`,
`examples/` or `tests/` reads the field: it is a leftover of a launcher that
no longer exists. The two example TOML files still set it, under a header
comment in Spanish that names the same missing launcher.

A field the framework never interprets, with a default that names one of its
examples, is not neutral world data. A game that wants to record which mode
to run keeps that in its own configuration.

Scope:

- Remove the public field `WorldConfig::example` and its default.
- `world.toml` files that still contain `example = …` keep parsing: the key
  is ignored, like any other unknown key (`WorldConfig` does not use
  `deny_unknown_fields`).
- Remove `example = …` from `examples/basic_world.toml` and
  `examples/minetest.toml`, and rewrite their header comment in English with
  the command that loads them.
- Out of scope: other fields of `WorldConfig`; the Spanish messages of the
  example sources.

Consumer impact:

- Breaking, at compile time only: code that reads `config.example` or names
  `example` in a `WorldConfig { … }` literal no longer compiles. Released in a
  0.x minor version (0.14.0).
- No runtime change: the framework never read the field.
- Existing `world.toml` files need no edit.

Affected modules: `src/world/config.rs`; `examples/basic_world.toml`,
`examples/minetest.toml`.

Rollback: nothing is saved by this field. Reverting the change restores it;
`world.toml` files are unaffected either way.
