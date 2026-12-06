# UI — delta for `ui-styling`

Adds requirements for text shadow, outlined menu buttons and the layout of
the loading screen to the `ui` capability. Existing requirements are
unchanged.

### Requirement: Shared text shadow
No plugin MUST insert `UiTextShadow`. While the resource exists, every entity with `ShadowedText` MUST have a Bevy `TextShadow` with the offset and color of the resource: an entity marked later MUST get it, a change of the resource MUST reach every marked entity, and removing the resource MUST remove the component from them. An entity without the marker MUST NOT be touched. `UiTextShadow::default()` MUST be an offset of `(1, 1)` and black at 75% opacity. The system MUST be registered once per app by `VoxelHudPlugin`, `HotbarContentPlugin` and `PickupNotificationPlugin`, and MUST run in `PostUpdate` before the UI is prepared.

The text of the retained HUD, the selected name, slot symbols and slot counts of the hotbar content, and both lines of a pickup notification MUST carry `ShadowedText`. Menu text and loading-screen text MUST NOT.

#### Scenario: No resource
- GIVEN a HUD, a hotbar and a notification on screen and no `UiTextShadow`
- WHEN a frame runs
- THEN none of their text MUST have a `TextShadow`

#### Scenario: Resource present
- GIVEN `UiTextShadow` inserted
- WHEN a frame runs
- THEN the text of the HUD, of the hotbar and of the notification MUST have a `TextShadow` with its offset and color

#### Scenario: Text of the game
- GIVEN a text entity of the game with `ShadowedText` and another without it that has its own `TextShadow`
- WHEN a frame runs with the resource present
- THEN the first MUST take the shared shadow and the second MUST keep its own

#### Scenario: Changed and removed at runtime
- GIVEN marked text with the shared shadow
- WHEN the resource is changed, and later removed
- THEN the text MUST take the new values, and then MUST have no `TextShadow`

### Requirement: Outlined menu buttons
`PauseMenuPlugin` MUST initialize `PauseMenuButtonOutlines` without replacing one the game inserted; its default MUST be no outline. When a menu is opened, a button drawn with `PauseMenuTheme::button` MUST take `button` and every other button, including the buttons of game-defined options, MUST take `secondary_button`. A button with an outline of positive width MUST have a border of that width on its four sides and the `normal` color, and MUST take the color of its interaction state whenever that state changes. An absent outline, or one whose width is not positive, MUST leave the button as it is spawned without the resource. An outline MUST NOT change the width, height or background of a button.

#### Scenario: Defaults
- GIVEN no `PauseMenuButtonOutlines`, or its default
- WHEN the pause menu is opened
- THEN no button MUST have a border width or a border color

#### Scenario: Secondary outline
- GIVEN an outline only for `secondary_button`
- WHEN the pause menu is opened
- THEN `Settings` and `Quit` MUST have the border and `Resume` MUST NOT

#### Scenario: Interaction
- GIVEN outlined buttons that are idle, hovered and pressed
- WHEN their interaction changes
- THEN each MUST have the `normal`, `hovered` and `pressed` color respectively

#### Scenario: Settings screen
- GIVEN outlines for both kinds and one game-defined option
- WHEN the settings screen is opened
- THEN `Back` MUST take `button`, and the eight arrows of the built-in rows and the two of the option MUST take `secondary_button`

### Requirement: Loading screen layout
`LoadingScreenPlugin` MUST initialize `LoadingScreenLayout` without replacing one the game inserted. Its default MUST draw the screen as before the resource existed: one text line of size 32 in the display font, and a bar of 400 by 20 pixels with a top margin of 20. With `heading` set, the overlay MUST have that text as its first line, in the display font and `heading_font_size`, and it MUST NOT change with progress; the progress line MUST follow it, in the text font and `status_font_size`. The bar MUST use `bar_width`, `bar_height` and `bar_margin_top`. The system MUST behave as with the default layout when the resource is absent.

The progress line MUST show `LoadingScreenConfig::title` until a progress update arrives, and then `status_format` with `{loaded}` and `{total}` replaced by the chunk counts and `{percent}` by the progress as a whole number from 0 to 100. The default format MUST be `"Loading... {loaded}/{total} chunks"`.

#### Scenario: Default layout
- GIVEN the default layout
- WHEN the overlay is spawned and progress 3 of 12 arrives
- THEN there MUST be one line, `"Loading..."` and then `"Loading... 3/12 chunks"`, and a bar of 400 by 20

#### Scenario: Heading and percentage
- GIVEN a heading `"Ceres Belt"`, a title `"Starting"` and the format `"{percent}%"`
- WHEN the overlay is spawned and progress 1 of 4 arrives
- THEN the lines MUST be `"Ceres Belt"` and `"Starting"`, and then `"Ceres Belt"` and `"25%"`

#### Scenario: Percentage out of range
- GIVEN a progress below 0, above 1 or not a number
- WHEN the progress line is built
- THEN `{percent}` MUST be `0`, `100` and `0`

#### Scenario: Bar size
- GIVEN a bar of 30% by 2 pixels with a top margin of 8
- WHEN the overlay is spawned
- THEN the track MUST have that width, height and margin
