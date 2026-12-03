# Design

## Where the conversions live

The two literals of the menu (`16.0` and `32.0`) become
`RENDER_DISTANCE_STEP` and `RENDER_DISTANCE_UNLOAD_MARGIN` in `settings.rs`,
and the menu uses them. `PersistedSettings::apply` and `capture` are the only
code that converts between the file and the resources, so the plugin and a
game that works by hand share them.

## Ranges are applied on load, not on parse

`PersistedSettings::load` keeps returning the file as written; changing it
would alter an existing public function. `apply` limits each value to the
range documented on its field. A field of view or a volume that is not a
finite number is skipped, because `f32::clamp` would pass a NaN through.

## Unload distance

The menu sets `unload_distance = load_distance + 32`. A game may configure a
larger margin in `world.toml`. If the plugin always rewrote the unload
distance, a player who never touched the render distance would lose that
margin at every start. So `apply` writes the two distances only when the
saved load distance differs from the configured one. The comparison uses
`WorldConfig` when it exists and `ChunkManager` otherwise.

## One place for the field of view

The menu edited only the camera `Projection`, so the current value was not in
any resource, and the camera-response system changes the projection for a few
frames on impacts. The menu now also writes `PlayerConfig::fov_degrees`, and
`capture` reads that field. Saving therefore does not need a camera query and
does not depend on which entity carries the camera.

A game that changes the field of view by writing the projection directly, and
not through the menu, must also write `PlayerConfig::fov_degrees` for the
value to be saved.

## Startup order

`load_settings_system` runs in `SettingsSystems::Load`, ordered after the
private `load_world_config` (which may insert `WorldConfig` through commands;
the ordering edge makes the scheduler apply them in between) and before
`spawn_player`, which copies the field of view and sensitivity into the
player. Both orderings are no-ops when the other plugin is not in the app.

## Resources are optional

Every configuration resource is taken as `Option`. The plugin applies and
captures what exists: a headless app without audio still loads the player
values. `capture` fills a missing resource with the default of its type so
the file is always complete.

## The path is a resource

`SettingsFile { path }` is inserted by the plugin and may be replaced. The
tests use it to write into a temporary directory. `PersistedSettings::save`
and `load` keep their relative `worlds/{name}/settings.json`, now through
`save_to` and `load_from`.

## Message registration

The plugin registers `SaveSettingsRequest` itself, so it runs without
`PauseMenuPlugin` (same rule as #62 and #70).

## Category

Default Implementation: it is a replaceable policy for where and when
presentation settings are stored. A game with other rules skips it.
