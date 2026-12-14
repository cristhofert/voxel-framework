# Archive — 2026-12-14

Issue #197, released in 0.15.0 (PR #211).

Delta specs applied to `openspec/specs/`:

- `headless/spec.md` (new capability): 2 requirements.

Changed by a later change of the same release: Its scenario "Keyboard input goes through Bevy's input path" said `PauseMenuState` becomes `Paused`; after `plugin-dependency-direction` it reads `PauseState`.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Nothing is drawn: no screenshot applies.
- Asset loads (fonts, sounds) never finish headless; only checked that the
  composition tolerates it for the plugins in the test, not for every plugin
  of the catalog (for example `CrosshairPlugin` variants, `SkyboxPlugin`
  modes other than the default, `AutomationPlugin`).
- A downstream game's own composition: out of this repository.
