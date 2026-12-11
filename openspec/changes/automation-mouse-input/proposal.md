# Mouse button and wheel steps for automation

Issue #188, needed to verify #175. `AutomationPlugin` drives the keyboard
(`key`) and presses UI elements (`ui_activate`, which writes `Interaction`
directly), but it cannot press a mouse button or turn the wheel. The
framework's own input adapters read exactly those: `mining_input_system`
holds `MouseButton::Left`, `placement_input_system` reads
`MouseButton::Right`, and `hotbar_input_system` reads `MouseWheel` messages.
A script cannot exercise them, so checking how they behave behind the pause
menu (#175) would need real input from the operating system.

Scope (minimal, decided by the owner):

- A `mouse_button` step: `button` (`left`, `right`, `middle`, `back`,
  `forward`) and `action` with the same meaning as for `key`: `tap` (default:
  pressed for exactly one frame), `press` (held until a `release`), `release`.
- A `scroll` step: `y`, a vertical amount in lines (positive turns the wheel
  away from the user, as `MouseWheel::y`), sent as one `MouseWheel` message
  for the primary window.
- Both also run through the remote `voxel.run` method, like every step.
- Out of scope, for later: the cursor position, and clicks at a position or on
  a UI element through the mouse (`ui_activate` is unchanged).

Affected modules: `src/automation/runtime.rs` only (new `AutomationStep`
variants, a `MouseButtonName` enum for the step's `button` field).
`docs/automation.md`, `README.md` (Test Automation), `CHANGELOG.md`.

Consumer impact:

- Only with the `automation` feature, which is off by default. A release
  build without it is unchanged.
- `AutomationStep` gains two variants. It is a public enum without
  `#[non_exhaustive]`: an exhaustive `match` on it in a game stops compiling.
  Games are not expected to match on it (they write scripts), but it is a
  source-breaking change for a 0.x minor release, noted in the changelog.
- Scripts gain two commands; existing scripts are unchanged.
- The plugin writes two more pieces of Bevy input state (mouse buttons and
  wheel messages). The "Isolation" requirement changes accordingly.

Rollback: revert the PR; no persistence format or public trait is involved.
