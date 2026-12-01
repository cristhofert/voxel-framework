# Test automation and inspection plugin

Checking a visual change today needs a person: someone has to run the game,
open the screen that changed and look. An agent or a script can run the tests
but cannot see a menu. The maintainer asked for a way to drive a game and
inspect it without watching the window.

Audit that preceded the design:

- Bevy 0.18.1; `bevy_remote` 0.18.1 (Bevy Remote Protocol) is available
  behind Bevy's `bevy_remote` feature and binds to `127.0.0.1` by default.
- The framework derives `Reflect` nowhere and registers no types, so BRP's
  generic queries see Bevy's components but not the framework's.
- UI buttons carry private marker enums and no public identifier. They react
  to changes of `Interaction`.
- The camera is a `Camera3d` on the player entity. Movement input requires a
  focused window with a captured cursor.
- Bevy provides `Screenshot` + `save_to_disk`; they need a window and a GPU.
- The framework has no main menu; it has a pause menu, a settings submenu, a
  loading screen, a crafting menu, the hotbar and the HUD.

Scope:

- `automation` cargo feature, off by default.
- `AutomationPlugin` (Convenience), inert unless built with
  `AutomationPlugin::enabled(config)`. No argument or environment parsing in
  the framework.
- Steps: `wait_frames`, `wait_until`, `key`, `ui_activate`, `ui_list`,
  `camera_teleport`, `camera_look_at`, `screenshot`, `quit`.
- Script mode: a JSON array of steps, a `report.json`, an error exit status.
- Remote mode: BRP over HTTP on loopback only, plus `voxel.status`,
  `voxel.ui_list` and `voxel.run`.
- `AutomationId`, a label component that is always compiled.
- `examples/basic_world` reads its own `--automation` /
  `--automation-remote` flags.
- Out of scope: tagging the framework's own UI with `AutomationId` (a later
  change), simulated mouse movement, reflection of framework types, running
  without a display.

Isolation, as required by the maintainer: the plugin changes no behavior of
the game or of other plugins. Outside `src/automation/` the change touches
only wiring (`Cargo.toml`, `src/lib.rs`, `src/prelude.rs`,
`src/plugin_category.rs`), the example, `.gitignore` (the output directory)
and documentation. No UI, player or menu module is edited.

Consumer impact: additive. Without the feature nothing new is compiled except
the `AutomationId` label. With the feature, `bevy_remote` and its HTTP
dependencies are built.

Rollback: remove the feature and the module; nothing else depends on them.

Substantial: new feature flag, new public types, a network listener. SDD files
are maintained directly because the referenced SDD skills are not installed in
this environment.
