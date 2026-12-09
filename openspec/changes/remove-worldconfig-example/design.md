# Design

## Remove rather than redocument

The issue offered two options: remove the field, or keep it and document it as
free game-owned data. Keeping it would leave a framework type carrying a
string whose only meaning came from a launcher that no longer exists, with a
default (`"basic_world"`) that names one of the crate's examples. A game that
needs such a value already owns its configuration. The owner of the
repository chose removal (2026-12-08), accepting a 0.x minor release.

## Compatibility of `world.toml`

`WorldConfig` derives `serde::Deserialize` without `deny_unknown_fields`, so
`toml` skips keys it does not know. Old files with `example = …` therefore keep
parsing with no migration step. A test pins that, so adding
`deny_unknown_fields` later would have to be a deliberate decision.

## No system order or generic changes

Only a field and its default function go away. No plugin, schedule or generic
parameter is touched.
