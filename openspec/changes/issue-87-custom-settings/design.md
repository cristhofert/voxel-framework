# Design

## A generic mechanism, not a built-in chamfer option

The request offers a built-in "Edge chamfer" option as a fallback. That would
put a default and a size chosen by the framework into every game's menu, and
the next game-specific option would need another change here. The framework
provides the mechanism and no option of its own.

## The framework does not interpret the values

An option is a key, a label, a kind and a value. The menu changes the value
and writes `SettingChanged`; the game maps it to `MeshConfig` or whatever it
controls. This keeps the framework free of bindings from setting keys to its
own resources, and lets one option drive several things.

## Two kinds

A toggle and a stepper cover the request and reuse the existing row (label,
two arrow buttons, value text). A toggle flips with either arrow and shows
`On` or `Off`. A stepper adds or subtracts its step and stops at its limits;
its text has as many decimals as the step needs, up to three. `SettingKind` is
`#[non_exhaustive]` so another kind can be added later.

`SettingDef` has private fields and constructors, so it can grow without
breaking callers. `SettingDef::stepper` repairs invalid input (swapped limits,
a step that is not positive, values that are not finite) and does not fail:
registration happens while the app is built, where a panic would be the only
way to report an error.

## Where the values are saved

Under a `custom` object in the same `settings.json`. A new field on
`PersistedSettings` would break every struct literal of it, including the one
in its own rustdoc, so the plugin merges the object into the JSON it writes
and reads it back separately. `PersistedSettings::load` ignores unknown keys,
so a file with `custom` is still read by code that works by hand.

When no option is registered the plugin writes exactly the file
`PersistedSettings::save_to` writes.

Each saved entry is checked on its own: a value of the wrong kind or not a
finite number falls back to the option's default, a number out of range moves
to the nearest limit, and one bad entry does not discard the others. A saved
key that is not registered is ignored, and dropped at the next save.

## When `SettingChanged` is written

- By the menu, on a press that changed the value (a stepper at its limit
  writes nothing and does not mark the resource as changed).
- By `load_settings_system`, once per option whose loaded value differs from
  the one in the resource. A game therefore needs one system: it applies the
  registered default itself and reacts to the message for everything else.
- Not by `CustomSettings::set`, which is plain data access.

A message written in `Startup` is still readable in the first `Update`.

## Message registration

`register_setting` and `PauseMenuPlugin` both register `SettingChanged`, and
`load_settings_system` takes the message storage as optional, so each of the
three pieces runs without the other two.

## Menu size

The panel grows by one row per option and does not scroll. Scrolling and
sections are left for a request that needs them.
