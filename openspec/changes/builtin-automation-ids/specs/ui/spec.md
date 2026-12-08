# UI — delta for `builtin-automation-ids`

Adds one requirement to the `ui` capability. Existing requirements are
unchanged.

### Requirement: Automation names of the built-in UI
The built-in screens MUST tag their elements with `AutomationId`, with these names, whether or not the `automation` feature is enabled:

| Screen | Element | Id |
|---|---|---|
| Pause menu | overlay | `pause.menu` |
| Pause menu | buttons | `pause.resume`, `pause.settings`, `pause.quit` |
| Settings | overlay | `settings.menu` |
| Settings | back button | `settings.back` |
| Settings | built-in row R (`fov`, `sfx_volume`, `render_distance`, `sensitivity`) | `settings.R.decrease`, `settings.R.increase`, `settings.R.value` |
| Settings | option registered with key K | `settings.custom.K.decrease`, `settings.custom.K.increase`, `settings.custom.K.value` |
| Hotbar | root | `hotbar` |
| Hotbar | slot N (from 0) | `hotbar.slot.N` |
| Hotbar, item content | selected-item name | `hotbar.selected_name` |
| Hotbar, item content | symbol and count of slot N | `hotbar.slot.N.symbol`, `hotbar.slot.N.count` |
| Loading screen | overlay, heading, status line | `loading.screen`, `loading.heading`, `loading.status` |
| Loading screen | bar and its fill | `loading.bar`, `loading.bar.fill` |

Each id MUST be on exactly one entity while its screen exists. An arrow id MUST be on the button entity, so `ui_activate` presses it, and a value id MUST be on the text entity that shows the current value. The tags MUST NOT change layout, styling, or behavior.

#### Scenario: Pause menu
- GIVEN the pause menu is spawned
- WHEN the entities with `AutomationId` are listed
- THEN `pause.menu`, `pause.resume`, `pause.settings` and `pause.quit` MUST each appear once, the three buttons on `Button` entities

#### Scenario: Settings rows
- GIVEN the settings screen is spawned with a registered option `difficulty`
- WHEN the entities with `AutomationId` are listed
- THEN every built-in row and `settings.custom.difficulty` MUST have its decrease and increase ids on buttons and its value id on the text that shows the value, and `settings.back` MUST be on a button

#### Scenario: Hotbar
- GIVEN a hotbar of N slots with the item content
- WHEN the entities with `AutomationId` are listed
- THEN `hotbar`, `hotbar.slot.0` to `hotbar.slot.(N-1)`, their symbol and count ids, and `hotbar.selected_name` MUST each appear once

#### Scenario: Loading screen
- GIVEN the loading screen is spawned with a heading and a progress bar
- WHEN the entities with `AutomationId` are listed
- THEN `loading.screen`, `loading.heading`, `loading.status`, `loading.bar` and `loading.bar.fill` MUST each appear once
