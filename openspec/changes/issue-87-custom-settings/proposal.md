# Options defined by the game in the settings menu

Request #87: the settings menu and `PersistedSettings` hold four fixed
options. A game cannot add an option of its own to that menu or keep its value
in the world's `settings.json`. The case behind the request is a toggle for the
mesher chamfer, which costs frames on older hardware.

Scope:

- `SettingDef::toggle` and `SettingDef::stepper`, registered with
  `App::register_setting` (`RegisterSettingExt`).
- `CustomSettings` resource with the definitions, in registration order, and
  the current values; `SettingValue`, `SettingKind`.
- `SettingChanged { key }` message.
- The settings screen of `PauseMenuPlugin` shows one row per option after the
  built-in rows, with the existing row layout and theme.
- `SettingsPlugin` saves the values under `custom` in `settings.json` and
  loads them at startup.
- Out of scope: other kinds of control (lists, key bindings, text); sections
  or scrolling in the menu; a built-in chamfer option; translating labels;
  changing the four built-in options; migrating or versioning the file.

Consumer impact: additive. A game that registers nothing has the same menu
and the same file. No existing struct gains a field; `PersistedSettings` is
unchanged, so code that builds it with a struct literal keeps compiling.
