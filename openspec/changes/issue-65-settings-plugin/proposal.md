# Settings plugin: load and save the pause menu settings of a world

Request #65: the framework defines `PersistedSettings` and its file, and the
pause menu sends `SaveSettingsRequest`, but nothing reads the file at startup
or writes it on request. Each game does that itself and has to copy facts that
only the menu knows: 16 world units per render-distance step, an unload
distance 32 units beyond the load distance, the valid ranges, and that the
menu edits the camera projection and not `PlayerConfig`.

Scope:

- `SettingsPlugin::with_world(name)`, opt-in, Default Implementation category.
  It inserts `SettingsFile` (`worlds/{name}/settings.json`), applies the file
  in `Startup` and writes it on `SaveSettingsRequest`.
- `SettingsSystems::{Load, Save}`, `load_settings_system`,
  `save_settings_system`, public so a game can order against them or register
  them by hand.
- `PersistedSettings::apply`, `capture`, `load_distance`, `save_to`,
  `load_from`.
- `RENDER_DISTANCE_STEP` and `RENDER_DISTANCE_UNLOAD_MARGIN`, used by the menu
  and by the plugin.
- The field of view buttons of the menu also write `PlayerConfig::fov_degrees`.
- Out of scope: new settings, a settings UI, key bindings, a settings file
  shared between worlds, migration of the file format, error reporting for
  I/O failures (they stay silent, as in `PersistedSettings::save`), adding the
  plugin to a bundle.

Consumer impact: additive. No existing struct gains a field and no existing
function changes its signature. A game that loads and saves by hand keeps
working; if it also adds the plugin, both write the same file. One behavior
change: the menu now writes `PlayerConfig::fov_degrees` when the field of view
changes.
