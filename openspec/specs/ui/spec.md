# UI Specification

## Purpose

Define the configurable presentation of the framework's default UI
(`src/ui/`): what a game can theme and lay out, and the defaults that keep the
built-in look, the fonts and crosshair it draws, the settings a game can
save and extend, and the automation names of its elements. The pause state itself (`PauseState`) is specified in
`architecture`; this file covers the pause menu screens built on it.

Source of truth: this file. Last updated by archive of `audio-ui-features` on 2026-12-17.

## Requirements

### Requirement: Pause menu theme
`PauseMenuPlugin` MUST initialize a `PauseMenuTheme` resource without replacing one the game inserted earlier. Its default, and the default `ButtonColors`, MUST equal the values the menu used before the resource existed: overlay `srgba(0, 0, 0, 0.78)`, header and value text white, row names `srgb(0.8, 0.8, 0.8)`, buttons `srgb(0.15, 0.15, 0.20)` / `srgb(0.25, 0.25, 0.35)` / `srgb(0.35, 0.35, 0.50)` for normal / hovered / pressed with white text, an invisible panel of automatic width with no padding, and square corners.

The pause menu and the settings submenu MUST each be a full-screen overlay with exactly one panel as its child, and the title and controls MUST be inside the panel. The overlay MUST use `overlay`; the panel MUST use `panel`, `panel_width`, `panel_padding` and `corner_radius`; the title MUST use `header`; settings row names MUST use `label` and row values `text`. `Resume` and `Back` MUST use `button`; every other button MUST use `secondary_button`. Each button MUST be spawned with its colors' `normal` background, their `text` label color and `corner_radius`, and MUST take the background matching its interaction state whenever that state changes. The systems MUST behave as with the default theme when the resource is absent.

#### Scenario: Default values
- GIVEN `PauseMenuTheme::default()` and `ButtonColors::default()`
- WHEN their fields are read
- THEN each MUST equal the constant the menu used before

#### Scenario: Background per interaction state
- GIVEN a `ButtonColors` with three different backgrounds
- WHEN `background` is called with `None`, `Hovered` and `Pressed`
- THEN it MUST return `normal`, `hovered` and `pressed` respectively

#### Scenario: Pause menu without the resource
- GIVEN no `PauseMenuTheme` resource
- WHEN the pause menu is spawned
- THEN the overlay, title, buttons and button labels MUST have the previous colors, and the panel MUST be transparent, automatically sized, unpadded, square, and lay out its children as a centered column with a 14 px gap

#### Scenario: Custom theme on the pause menu
- GIVEN a theme whose values all differ
- WHEN the pause menu is spawned
- THEN the overlay, the panel's background, width, padding and radius, and the title MUST carry the theme's values, `Resume` MUST use `button` and `Settings` and `Quit` MUST use `secondary_button`, for background, label color and radius

#### Scenario: Panel holds the buttons
- GIVEN a spawned pause menu
- WHEN the hierarchy is inspected
- THEN the three buttons MUST be children of the single panel

#### Scenario: Settings submenu without the resource
- GIVEN no `PauseMenuTheme` resource
- WHEN the settings submenu is spawned
- THEN the overlay, title, row name, row value and all nine buttons MUST have the previous colors and the panel MUST be transparent, automatically sized and unpadded

#### Scenario: Custom theme on the settings submenu
- GIVEN a theme whose values all differ
- WHEN the settings submenu is spawned
- THEN the overlay, panel and title MUST carry the theme's values, the four row names MUST use `label`, the row value MUST use `text`, `Back` MUST use `button` and the eight arrow buttons MUST use `secondary_button`

#### Scenario: Pause buttons per interaction state
- GIVEN a custom theme and pause-menu buttons that are idle, hovered and pressed
- WHEN the pause button handler runs
- THEN `Resume` MUST get the matching `button` background and `Settings` and `Quit` the matching `secondary_button` background

#### Scenario: Settings buttons per interaction state
- GIVEN a custom theme and settings buttons that are idle, hovered and pressed
- WHEN the settings button handler runs
- THEN `Back` MUST get the matching `button` background and the arrow buttons the matching `secondary_button` background

#### Scenario: Button handlers without the resource
- GIVEN no `PauseMenuTheme` resource and buttons of both menus in the three states
- WHEN both handlers run
- THEN the backgrounds MUST be the previous normal, hovered and pressed colors

### Requirement: Loading screen theme
`LoadingScreenPlugin` MUST initialize a `LoadingScreenTheme` resource without replacing one the game inserted earlier. Its default MUST be `bar_color = srgba(0.2, 0.7, 0.3, 1.0)` and `bar_background = srgba(0.2, 0.2, 0.2, 1.0)`. When the progress bar is shown, its fill MUST use `bar_color` and the track that contains it MUST use `bar_background`. The theme MUST NOT change what `LoadingScreenConfig` controls, and the overlay MUST be spawned with the default bar colors when the resource is absent.

#### Scenario: Default values
- GIVEN `LoadingScreenTheme::default()`
- WHEN its fields are read
- THEN they MUST equal the previous hardcoded colors

#### Scenario: Loading bar without the resource
- GIVEN a default `LoadingScreenConfig` and no `LoadingScreenTheme`
- WHEN the overlay is spawned
- THEN the fill and its parent track MUST have the previous colors

#### Scenario: Custom loading theme
- GIVEN a `LoadingScreenTheme` with two other colors
- WHEN the overlay is spawned
- THEN the fill MUST use `bar_color`, its parent track `bar_background`, and the overlay background MUST still come from `LoadingScreenConfig`

#### Scenario: Bar hidden
- GIVEN `show_progress_bar = false` and a `LoadingScreenTheme`
- WHEN the overlay is spawned
- THEN no track and no fill MUST exist

### Requirement: Pickup notification defaults
`PickupNotificationPlugin<I>` MUST initialize `PickupNotificationFilter`, `PickupNotificationLayout` and `PickupNotificationSeen<I>` without replacing resources the game inserted earlier, and MUST register `ShowPickupNotification<I>`. With the defaults (`Every`; top-right anchor, offset `[16, 16]`, no background, padding, accent bar or label) the notification container and each notification entity MUST be the same as before this change: a single text entity per pickup, child of an absolutely positioned column at `top: 16`, `right: 16`.

#### Scenario: Defaults
- GIVEN the plugin and no option resource inserted by the game
- WHEN a frame runs and an item is picked up
- THEN the filter MUST be `Every`, the layout MUST equal its documented default, the container node MUST equal the previous fixed node, and the notification MUST be one childless text entity with the `+N name` line, size 18, the configured text color and no background

#### Scenario: Resources inserted by the game
- GIVEN a filter and a layout inserted before the plugin is added
- WHEN the app starts
- THEN both resources MUST keep the game's values

### Requirement: Pickup notification filter
The filter MUST be read each time pickups are processed. Under `Every`, each `ItemPickedUp<I>` MUST produce a notification and the seen record MUST NOT be written. Under `FirstPerItemType`, a pickup MUST produce a notification only if its item type is not in `PickupNotificationSeen<I>` and was not already queued in the same frame; the type MUST be recorded when, and only when, its notification is spawned. Under `OnRequest`, no `ItemPickedUp<I>` MUST produce a notification.

#### Scenario: Every pickup
- GIVEN the `Every` filter
- WHEN the same item type is picked up in two frames
- THEN two notifications MUST be shown and the seen record MUST stay empty

#### Scenario: First time per item type
- GIVEN the `FirstPerItemType` filter
- WHEN an item type is picked up twice and then a different type once
- THEN the first pickup of each type MUST notify, the repeated one MUST NOT, and both types MUST be recorded as seen

#### Scenario: Same type twice in one frame
- GIVEN the `FirstPerItemType` filter
- WHEN two pickups of one unseen type arrive in the same frame
- THEN exactly one notification MUST be shown, for the first of them

#### Scenario: Seen record restored and cleared
- GIVEN the `FirstPerItemType` filter and a type inserted into the seen record by the game
- WHEN that type is picked up, the record is cleared, and it is picked up again
- THEN the first pickup MUST NOT notify and the second MUST

#### Scenario: Pickup that cannot be shown
- GIVEN the `FirstPerItemType` filter and `max_notifications` of zero
- WHEN an item is picked up, the limit is raised, and the item is picked up again
- THEN the first pickup MUST NOT be recorded as seen and the second MUST notify

### Requirement: Explicit notification requests
Each `ShowPickupNotification<I>` MUST produce a notification formatted like a pickup's under every filter, subject to `PickupNotificationConfig::visible` and `max_notifications`, and MUST NOT read or write the seen record.

#### Scenario: Game-defined rule
- GIVEN the `OnRequest` filter
- WHEN an item is picked up and then a request for another item is written
- THEN the pickup MUST NOT notify and the request MUST

#### Scenario: Request under another filter
- GIVEN the `FirstPerItemType` filter and one type already seen
- WHEN requests for the seen type and for an unseen type are written
- THEN both MUST be shown and the seen record MUST be unchanged

### Requirement: Pickup notification placement
The container MUST be positioned from `PickupNotificationLayout::anchor` and `offset`, at startup and whenever the resource changes. On an axis anchored to an edge only that edge MUST be set, to the offset component; on a centered axis both edges MUST be set, to the component and its negation, and content MUST be centered. Notifications MUST be aligned to the anchor's horizontal side. Non-finite offset components MUST count as zero.

#### Scenario: Corner anchor
- GIVEN a layout anchored bottom-left with offset `[24, 40]`
- WHEN the app starts
- THEN the container MUST have `left: 24`, `bottom: 40`, no `top` or `right`, and start-aligned items

#### Scenario: Centered anchor
- GIVEN a layout anchored at the center with offset `[10, -20]`
- WHEN the app starts
- THEN the container MUST have `left: 10`, `right: -10`, `top: -20`, `bottom: 20` and centered items and content

#### Scenario: Layout changed at runtime
- GIVEN a running app with the default layout
- WHEN the layout is replaced by a top-left one with a non-finite vertical offset
- THEN after one frame the container MUST be anchored left and top, with the non-finite component as zero and no `right`

### Requirement: Pickup notification decoration
When the layout has a background, positive padding, an accent bar with a finite positive width, or a label, a notification MUST be a row carrying the background, with the accent bar (if any) first and then a column holding the label line (if any) above the item line, padded by `padding`. Decoration MUST be read when the notification is spawned. The label MUST use the same font size as the item line. An accent bar whose width is not finite and positive MUST NOT be spawned.

#### Scenario: Background, accent bar and label
- GIVEN a layout with background, padding, accent bar and label
- WHEN an item is picked up
- THEN the notification root MUST carry the background and no text, its children MUST be the bar (configured width and color) and the body (configured padding), and the body's children MUST be the label (configured text and color) and the item line

#### Scenario: Background only
- GIVEN a layout with a background and an accent bar of width zero
- WHEN an item is picked up
- THEN the notification MUST have a body with only the item line, and no bar or label entity MUST exist

### Requirement: Shared fonts resource
`UiFonts` MUST be a public resource with a `display` and a `text` font handle, available without the `items` feature. `UiFonts::default()` MUST hold two default handles. `UiFonts::new(display, text)` MUST store the two handles as given and `UiFonts::uniform(font)` MUST store the same handle in both fields. `LoadingScreenPlugin`, `VoxelHudPlugin`, `HotbarContentPlugin<I>` and `PickupNotificationPlugin<I>` MUST each initialize `UiFonts` without replacing a resource the game inserted earlier, and adding several of them MUST NOT fail.

#### Scenario: Defaults
- GIVEN `UiFonts::default()`
- WHEN its fields are read
- THEN both MUST equal the default font handle

#### Scenario: Uniform
- GIVEN `UiFonts::uniform(font)`
- WHEN its fields are read
- THEN both MUST equal `font`

#### Scenario: Resource inserted by the game
- GIVEN `UiFonts` inserted before the plugins are added, and the shared registration performed twice
- WHEN a frame runs
- THEN the resource MUST keep the game's handles

### Requirement: Default font is unchanged
With `UiFonts` at its default, or absent when a spawning system is run without its plugin, every text drawn by the four plugins MUST have the same `TextFont` as before this change: the default font handle and the previous size.

#### Scenario: Loading screen
- GIVEN the loading overlay spawned without a `UiFonts` resource, or with the plugin and no font configured
- WHEN the title is read
- THEN its `TextFont` MUST equal `TextFont::from_font_size(32.0)`

#### Scenario: Retained HUD
- GIVEN `VoxelHudPlugin` and one text element
- WHEN a frame runs
- THEN the text MUST have the default font handle and the theme's font size

#### Scenario: Hotbar and notifications
- GIVEN the hotbar content plugin, or a pickup notification with a label, and no font configured
- WHEN the text is read
- THEN every text entity MUST have the default font handle

### Requirement: Font per role
The loading screen title MUST use `UiFonts::display`. Retained HUD text, the hotbar selected name, slot symbols and slot counts, and the item line and the label line of a pickup notification MUST use `UiFonts::text`. Font sizes MUST NOT depend on `UiFonts`.

#### Scenario: Loading title
- GIVEN distinct `display` and `text` handles inserted before `LoadingScreenPlugin`
- WHEN the overlay is spawned
- THEN the title MUST carry the `display` handle at size 32

#### Scenario: Hotbar text
- GIVEN distinct handles and a 14-slot hotbar with content
- WHEN a frame runs
- THEN the name, the 14 symbols and the 14 counts MUST carry the `text` handle

#### Scenario: Notification lines
- GIVEN distinct handles and a layout with a label
- WHEN an item is picked up
- THEN the item line and the label MUST carry the `text` handle at size 18

#### Scenario: HUD text
- GIVEN distinct handles inserted before `VoxelHudPlugin`
- WHEN a text element is rendered
- THEN it MUST carry the `text` handle

### Requirement: HUD element font
`HudElementDefinition::font(handle)` MUST set a font for that element that takes precedence over `UiFonts::text`, and MUST work when `UiFonts` is at its default. `font_override()` MUST return the handle, or `None` when it was not set. Two definitions that differ only in their font MUST NOT be equal. The handle MUST NOT be serialized and MUST NOT be part of `HudElementSnapshot`; a deserialized definition MUST have no font override.

#### Scenario: Precedence
- GIVEN shared fonts and two text elements, one with its own font
- WHEN a frame runs
- THEN the plain element MUST carry `UiFonts::text` and the other its own handle

#### Scenario: Without shared fonts
- GIVEN default `UiFonts` and an element with its own font
- WHEN a frame runs
- THEN the element MUST carry its own handle

#### Scenario: Serialized data
- GIVEN a definition with a font and the same definition without it
- WHEN both are serialized and their snapshots compared
- THEN the JSON and the snapshots MUST be equal, and deserializing MUST give the definition without a font

### Requirement: Fonts changed at runtime
A change to `UiFonts` MUST be applied to the text that is already spawned, not only to text spawned later. The loading screen title, the hotbar text and the visible pickup notifications MUST carry the new handles at the end of the frame in which the resource changed. Retained HUD text without its own font MUST carry the new handle after its next `HudSystemSet::Render` pass, with its element tree kept. Replacing a HUD definition with one that differs only in its font MUST update the text with its element tree kept. Text that the framework did not spawn MUST NOT be changed.

#### Scenario: Loading title
- GIVEN a spawned overlay with the default font
- WHEN `UiFonts` is inserted and a frame runs, and a progress message then replaces the title text
- THEN the title MUST carry the `display` handle at size 32, before and after the progress update

#### Scenario: Notifications
- GIVEN one visible notification with a label and the default font
- WHEN `UiFonts` changes, a frame runs and another item is picked up
- THEN the lines of both notifications MUST carry the new handle

#### Scenario: Hotbar
- GIVEN a count shrunk to fit its slot
- WHEN `UiFonts` changes and a frame runs
- THEN every hotbar text MUST carry the new handle and the count MUST keep its fitted size

#### Scenario: HUD
- GIVEN a plain text element and one with its own font
- WHEN `UiFonts` changes, and `text` is later set back to the default handle
- THEN the plain element MUST follow both changes with the same child entities, and the other MUST keep its own font

#### Scenario: HUD definition replaced
- GIVEN a rendered text element
- WHEN the definition is replaced by one with a font
- THEN the text MUST carry that font and the same child entities MUST remain

#### Scenario: Text of the game
- GIVEN a text entity that the framework did not spawn
- WHEN `UiFonts` changes
- THEN its `TextFont` MUST be unchanged

### Requirement: Crosshair defaults
`CrosshairPlugin` MUST initialize `CrosshairStyles` and `CrosshairTarget` without replacing resources the game inserted earlier. `CrosshairStyles::default()` MUST have no `idle` and no `targeting` style, `CrosshairTarget::default()` MUST be `Idle`, and `CrosshairStyle::default()` MUST be a cross with the default measures and color of `CrosshairConfig`. With the default styles the crosshair MUST be the same entities as before this change, in both states: a full-screen root and four arm nodes positioned from `CrosshairConfig`. When `CrosshairConfig::visible` is `false` at startup, no crosshair entity MUST be spawned in any state.

#### Scenario: Defaults
- GIVEN the plugin and no crosshair resource inserted by the game
- WHEN a frame runs
- THEN five crosshair nodes MUST exist, and the arms MUST have the sizes and offsets the previous code produced

#### Scenario: State change without styles
- GIVEN the default styles
- WHEN `CrosshairTarget` becomes `Targeting`
- THEN the same four arm entities MUST remain

#### Scenario: Resources inserted by the game
- GIVEN styles, a target and a reach inserted before the plugins are added
- WHEN the app is built
- THEN the three resources MUST keep the game's values

#### Scenario: Hidden crosshair
- GIVEN `visible` set to `false` and both styles set
- WHEN the state changes
- THEN no crosshair entity MUST exist

### Requirement: Crosshair style per state
The style to draw MUST be `idle` while the state is `Idle`, and `targeting` while it is `Targeting`, falling back to `idle` when `targeting` is `None`. A state left without a style MUST draw the classic cross from `CrosshairConfig`. The crosshair MUST be redrawn when `CrosshairStyles` or `CrosshairTarget` changes and the resulting look differs from the one on screen, and MUST NOT be rebuilt otherwise.

#### Scenario: Two styles
- GIVEN an idle dot and a targeting diamond
- WHEN the state goes `Idle`, `Targeting`, `Targeting`, `Idle`
- THEN the dot, the diamond, the same diamond entity and the dot MUST be shown in turn

#### Scenario: Targeting style only
- GIVEN no idle style and a targeting cross style
- WHEN the state becomes `Targeting` and then `Idle`
- THEN the styled cross MUST replace the four classic arms and the four classic arms MUST come back

#### Scenario: Styles changed at runtime
- GIVEN a running app with the default styles
- WHEN an idle style is set
- THEN after one frame the classic arms MUST be replaced by that style

### Requirement: Crosshair shapes
A styled shape MUST be a single child of the centering root. `Cross` MUST be a square of side `2 × (gap + size)` holding four arms of length `size` and width `thickness` that start `gap` from its center. `Dot` MUST be a filled node of diameter `size` with fully rounded corners. `Diamond` MUST be an outlined square rotated 45 degrees whose corner-to-corner width is `size` and whose outline is `thickness`, at most half its side. `Image` MUST be a square of side `size` showing the handle tinted with the style's color. Measures that are negative or not finite MUST count as zero.

#### Scenario: Cross geometry
- GIVEN a cross style with size 10, gap 3 and thickness 2
- WHEN its layout is computed
- THEN the square MUST be 26 wide and each arm MUST start 3 from the center

#### Scenario: Invalid measures
- GIVEN non-finite or negative measures
- WHEN a layout is computed
- THEN every length MUST be zero

#### Scenario: Image
- GIVEN an idle image style with a tint
- WHEN it is drawn
- THEN one node of the configured side MUST carry the handle and the tint

### Requirement: Published target state
`CrosshairTarget` MUST be a public resource that the framework only writes through `crosshair_target_system`. `CrosshairPlugin` and `CrosshairTargetPlugin<V>` MUST order `CrosshairSystems::Publish` before `CrosshairSystems::Render` in `Update`, and the crosshair MUST be redrawn in `Render`.

#### Scenario: Same-frame update
- GIVEN the adapter, both styles and a minable voxel in reach
- WHEN the first frame runs
- THEN the targeting style MUST be on screen at the end of that frame

### Requirement: Raycast adapter
`CrosshairTargetPlugin<V>` MUST be opt-in and MUST NOT be added by `UiPlugin` or a convenience bundle. It MUST initialize `CrosshairReach` (default `6.0`) and `CrosshairTarget`. Each frame, `crosshair_target_system` MUST set `Targeting` when the first solid voxel along the forward direction of the single `Camera3d`, within `CrosshairReach::max_distance`, has a `mining_level` not greater than `ToolStats::tool_level`, and `Idle` otherwise. A missing `ToolStats` MUST count as level `0`. Without exactly one `Camera3d`, without a `ChunkManager`, or with a reach that is not finite and positive, the state MUST be `Idle`. The resource MUST be marked as changed only when the state changes.

#### Scenario: Reach
- GIVEN a minable voxel three units in front of the camera
- WHEN the reach is 6, then 2, then not a number
- THEN the state MUST be `Targeting`, `Idle` and `Idle`

#### Scenario: Tool level
- GIVEN a voxel of mining level 2 in reach
- WHEN there is no `ToolStats`, then tool level 1, then tool level 2
- THEN the state MUST be `Idle`, `Idle` and `Targeting`

#### Scenario: Nothing to point at
- GIVEN a state of `Targeting` and either an empty view or no camera
- WHEN a frame runs
- THEN the state MUST be `Idle`

#### Scenario: Stable state
- GIVEN a voxel in reach for three frames
- WHEN a system counts the frames in which the resource is changed
- THEN it MUST count one

### Requirement: Settings file of a world
`SettingsPlugin` MUST read and write the file `WorldStorage::settings_file()`
(`{root}/{world}/settings.json`). With `WorldStorage::disabled()` it MUST NOT
read or write any file: the configured values stay, and a
`SaveSettingsRequest` writes nothing.

#### Scenario: Settings under a chosen root
- GIVEN `WorldStorage::new(temp, "alpha")` and a `SaveSettingsRequest`
- WHEN `Update` runs
- THEN `temp/alpha/settings.json` MUST exist

#### Scenario: Settings without storage
- GIVEN `WorldStorage::disabled()` and a configured field of view
- WHEN the app starts
- THEN the field of view MUST be unchanged

### Requirement: Saved settings are applied at startup
In `Startup`, `load_settings_system` MUST write the saved field of view and sensitivity to `PlayerConfig`, the saved volume to `SfxConfig`, and the saved render distance to `WorldConfig` and `ChunkManager`, each only when the resource exists. It MUST run before `spawn_player` and after the `world.toml` load of `WorldConfigPlugin`.

#### Scenario: Saved file
- GIVEN a file with field of view 75, volume 0.4, 12 chunks and sensitivity 60
- WHEN the app starts
- THEN `PlayerConfig` MUST hold 75° and 0.6, `SfxConfig::volume` MUST be 0.4, and `WorldConfig` and `ChunkManager` MUST hold a load distance of 192 and an unload distance of 224

#### Scenario: Player spawned in the same startup
- GIVEN a saved field of view of 75 and `spawn_player` in `Startup`
- WHEN the app starts
- THEN the spawned camera MUST have a field of view of 75°

### Requirement: A file that cannot be used changes nothing
A missing file, or a file that cannot be parsed, MUST leave every configuration resource as it was.

#### Scenario: Missing file
- GIVEN no settings file and a configured field of view of 101
- WHEN the app starts
- THEN the field of view MUST stay 101 and the distances MUST stay as configured

### Requirement: Saved values are limited to the menu ranges
`PersistedSettings::apply` MUST limit the field of view to 50–120, the volume to 0–1, the render distance to 4–32 chunks and the sensitivity to 10–100 percent. A field of view or volume that is not a finite number MUST be skipped.

#### Scenario: Out of range
- GIVEN a file with field of view 500, volume −3, 1000 chunks and sensitivity 0
- WHEN it is applied
- THEN the values MUST be 120°, 0, 32 chunks and 0.1

### Requirement: Configured unload distance is kept
When the saved render distance, limited to 4–32, equals the configured load distance in whole chunks (rounded to the nearest count and limited to 4–32, as `PersistedSettings::capture` saves it), `apply` MUST NOT change the load or unload distance. Otherwise the load distance MUST become the saved count times `RENDER_DISTANCE_STEP` and the unload distance the load distance plus `RENDER_DISTANCE_UNLOAD_MARGIN`.

#### Scenario: Same render distance
- GIVEN a configured load distance of 192 with an unload distance of 400, and a file with 12 chunks
- WHEN it is applied
- THEN the unload distance MUST stay 400

#### Scenario: Load distance that is not whole chunks
- GIVEN a configured load distance of 150 with an unload distance of 200, and a file with 9 chunks
- WHEN it is applied
- THEN the load distance MUST stay 150 and the unload distance 200, in `WorldConfig` and `ChunkManager`

#### Scenario: Different render distance
- GIVEN a configured load distance of 150 with an unload distance of 200, and a file with 10 chunks
- WHEN it is applied
- THEN the load distance MUST become 160 and the unload distance 192, in `WorldConfig` and `ChunkManager`

### Requirement: The file is written on request
When at least one `SaveSettingsRequest` arrives, `save_settings_system` MUST write `PersistedSettings::capture` of the current resources to the settings file. A missing resource MUST contribute the default of its type. `SettingsPlugin` MUST register `SaveSettingsRequest`, so it runs without `PauseMenuPlugin`.

#### Scenario: Round trip
- GIVEN a field of view changed to 65 and a `SaveSettingsRequest`
- WHEN a second app starts with the same file
- THEN its `PlayerConfig::fov_degrees` MUST be 65

#### Scenario: No resources
- GIVEN an app with only `MinimalPlugins` and `SettingsPlugin`
- WHEN it starts and a `SaveSettingsRequest` is written
- THEN no system MUST fail

### Requirement: The menu writes the configured field of view
The field of view buttons of the settings menu MUST write the new value to `PlayerConfig::fov_degrees` when that resource exists, in addition to the camera projection.

#### Scenario: Field of view button
- GIVEN a camera and a `PlayerConfig` at 70°
- WHEN the increase button is pressed
- THEN both MUST be 75°

### Requirement: Registering options
`App::register_setting(def)` MUST create `CustomSettings` if needed, register `SettingChanged`, and add the option with its default value. Options MUST keep their registration order. Registering a key again MUST replace the definition in place and keep the current value when it is valid for the new definition.

#### Scenario: Defaults
- GIVEN a toggle with default `true` and a stepper with default `1.0`
- WHEN the values are read
- THEN `bool` MUST return `Some(true)` and `number` MUST return `Some(1.0)`

#### Scenario: Wrong kind
- GIVEN a toggle
- WHEN `number` is read for its key
- THEN the result MUST be `None`

### Requirement: Valid values only
`CustomSettings::set` MUST ignore an unknown key, a value of the wrong kind and a number that is not finite, and MUST move a number outside the limits to the nearest limit. `SettingDef::stepper` MUST produce a valid definition from any input.

#### Scenario: Out of range
- GIVEN a stepper from 0.5 to 2.0
- WHEN 50 is set
- THEN the value MUST be 2.0

### Requirement: Steps
`CustomSettings::step` MUST flip a toggle in either direction, and MUST add or subtract the step of a stepper without leaving its limits. It MUST return whether the value changed.

#### Scenario: Limit
- GIVEN a stepper at its upper limit
- WHEN it is stepped up
- THEN the value MUST stay and the result MUST be `false`

### Requirement: Rows in the settings menu
The settings screen MUST show one row per registered option after the four built-in rows and before the Back button, in registration order, with the option's label and its current value (`On` or `Off` for a toggle; a number for a stepper). Without registered options the screen MUST be the same as before.

#### Scenario: Order
- GIVEN the options "Edge chamfer" and "UI scale"
- WHEN the settings screen opens
- THEN the texts MUST appear in the order Sensitivity, Edge chamfer, UI scale, Back

### Requirement: Presses
A press on a button of an option row MUST step the option, update the value text of that row and write one `SettingChanged` with its key. A press that does not change the value MUST write nothing.

#### Scenario: Toggle
- GIVEN a toggle that is on
- WHEN one of its buttons is pressed
- THEN the value MUST be off, the row MUST show `Off`, and one `SettingChanged` MUST be written

### Requirement: Saved with the built-in settings
On `SaveSettingsRequest`, `SettingsPlugin` MUST write the value of every registered option under `custom` in the settings file, next to the four built-in values, which MUST stay readable by `PersistedSettings::load_from`. Without registered options the file MUST NOT contain `custom`.

#### Scenario: Saved
- GIVEN a toggle set to off and a save request
- WHEN the file is read
- THEN `custom.chamfer` MUST be `false`

### Requirement: Loaded at startup
At startup `SettingsPlugin` MUST write the saved values to `CustomSettings` and one `SettingChanged` for each option whose value changed. A missing key, a value of the wrong kind or a value that is not a finite number MUST leave the default; a number out of range MUST move to the nearest limit; a saved key that is not registered MUST be ignored. A missing file MUST leave the options as they are.

#### Scenario: Round trip
- GIVEN a saved file with the toggle off
- WHEN a second app with the same options starts
- THEN the toggle MUST be off and exactly one `SettingChanged` MUST be written, for that key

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

### Requirement: Menu fonts follow the shared fonts
The pause menu and the settings screen MUST read `UiFonts` when they are spawned, and MUST be spawned as before when the resource does not exist. A field of `UiFonts` that holds the default handle MUST be treated as not chosen.

The font of the menu text (button labels, setting labels and values) MUST be `PauseMenuConfig::font` when the game set it, that is, when it is neither the default handle nor the embedded font that `PauseMenuPlugin` loaded into it. Otherwise it MUST be `UiFonts::text` when that field is chosen, and `PauseMenuConfig::font` when it is not.

The font of the titles (`PAUSED`, `SETTINGS`) MUST be `UiFonts::display` when that field is chosen, and the font of the menu text otherwise.

`UiFonts` MUST NOT change the font size or the color of any menu text, and MUST NOT change the font of the text spawned with `PauseMenuConfig::symbol_font`. `PauseMenuPlugin` MUST NOT initialize `UiFonts`.

#### Scenario: No shared fonts
- GIVEN a `PauseMenuConfig` with a font F and no `UiFonts`, or `UiFonts::default()`
- WHEN the pause menu and the settings screen are opened
- THEN the titles and the menu text MUST use F

#### Scenario: Shared fonts alone
- GIVEN `UiFonts::new(D, T)` and a `PauseMenuConfig` at its default
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use T

#### Scenario: Embedded menu font
- GIVEN `UiFonts::new(D, T)` and a `PauseMenuConfig` whose font is the embedded font the plugin loaded
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use T

#### Scenario: Menu font set by the game
- GIVEN `UiFonts::new(D, T)` and a `PauseMenuConfig` with a font F of the game
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use F

#### Scenario: Only a text font
- GIVEN a `UiFonts` with `text = T` and a default `display`, and a default `PauseMenuConfig`
- WHEN the menus are opened
- THEN the titles and the menu text MUST use T

#### Scenario: Only a display font
- GIVEN a `UiFonts` with `display = D` and a default `text`, and a `PauseMenuConfig` with a font F
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use F

#### Scenario: Size, color and symbols
- GIVEN `UiFonts::new(D, T)` and no theme
- WHEN the menus are opened
- THEN `PAUSED` MUST have size 52 and `SETTINGS` size 42, the title color MUST be the one of the theme, and the arrows of the settings rows MUST use `PauseMenuConfig::symbol_font`

#### Scenario: Removed between two openings
- GIVEN a pause menu opened with `UiFonts::new(D, T)` and a menu font F of the game
- WHEN the menu is closed, `UiFonts` is removed and the menu is opened again
- THEN `PAUSED` MUST use F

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

### Requirement: Crosshair hidden while paused
When `PauseState` exists, `CrosshairPlugin` MUST set the crosshair root to
`Visibility::Hidden` in the frame the state becomes `Paused`, and to
`Visibility::Inherited` in the frame it becomes `Playing`. It MUST NOT write
the visibility in a frame where the state did not change, and MUST NOT write
it at all when `PauseState` does not exist.

#### Scenario: Paused and resumed
- GIVEN `PauseState` and `CrosshairPlugin`
- WHEN the state goes `Paused` then `Playing`
- THEN the crosshair root MUST be hidden and then inherited

### Requirement: Framework text uses the weight of its font file
Text spawned by `LoadingScreenPlugin`, `VoxelHudPlugin`, `HotbarContentPlugin`, `PickupNotificationPlugin` and `PauseMenuPlugin` MUST have its `TextFont::weight` set to the weight class of the file of its font, before the UI text of the frame is laid out, once that font asset is loaded. Until the asset is loaded the weight MUST stay as spawned. When the font of such text changes, or its asset is reloaded, the weight MUST follow the new file. For a font collection the weight MUST be the one of its last face, the face Bevy uses. A file whose weight cannot be read MUST leave the weight unchanged.

The framework MUST NOT change the weight of text it did not spawn.

#### Scenario: Bold file
- GIVEN framework text spawned with a loaded font whose weight class is 700
- WHEN a frame runs
- THEN its `TextFont::weight` MUST be 700
- AND the face that lays out the text MUST be the face of that file, whatever other fonts are loaded

#### Scenario: Font loaded later
- GIVEN framework text spawned with a handle whose asset is not loaded
- WHEN a frame runs, then the asset is added with weight class 700 and a frame runs
- THEN the weight MUST be 400 after the first frame and 700 after the second

#### Scenario: Font changed
- GIVEN framework text with a 700 file
- WHEN its font is replaced by a 400 file and a frame runs
- THEN its weight MUST be 400

#### Scenario: Text of the game
- GIVEN a text entity of the game with the same 700 font and the default weight
- WHEN a frame runs
- THEN its weight MUST stay 400

### Requirement: Render distance shown as saved
The settings screen MUST show the render distance as the load distance of `WorldConfig` in whole chunks, rounded to the nearest count and limited to 4–32, which is the value `PersistedSettings::capture` saves. Odd counts MUST be shown as they are. The render distance arrows MUST set the load distance to the next even count above (increase) or below (decrease) the shown one, limited to 4–32. Opening the screen MUST NOT change the load distance.

#### Scenario: Default load distance
- GIVEN `WorldConfig::default()`, with a load distance of 150 world units
- WHEN the settings screen opens
- THEN it MUST show `9 chunks`, and `capture` MUST save 9

#### Scenario: Arrows from odd and even counts
- GIVEN load distances of 150, 8 × 16, 31 × 16, 5 × 16, 32 × 16 and 4 × 16 world units
- WHEN the increase or decrease arrow is pressed
- THEN 150 MUST become 10 or 8 chunks, 8 chunks MUST become 10 or 6, 31 MUST increase to 32, 5 MUST decrease to 4, and 32 and 4 MUST stay at their limit

### Requirement: Gameplay input set
The framework MUST provide a public system set `GameplayInputSystems`, available with every feature combination. The `Update` systems added by `MiningInputPlugin`, `PlacementInputPlugin` and `HotbarPlugin` MUST belong to it. Without a run condition configured by the game or by `PausePlugin`, the set MUST run every frame.

#### Scenario: No pause menu
- GIVEN the input adapters without `PauseMenuPlugin`
- WHEN the left button is held at a voxel, the right button is pressed at a voxel, or a digit key is pressed
- THEN the voxel MUST be mined, a voxel MUST be placed, and the hotbar selection MUST change, as before

#### Scenario: Condition of the game
- GIVEN a game that configures `GameplayInputSystems` with a run condition that is false
- WHEN a digit key is pressed
- THEN the hotbar selection MUST NOT change

### Requirement: Gameplay input stops while paused
`PausePlugin` (added by `PauseMenuPlugin`) MUST run `GameplayInputSystems` only while `PauseState` is `Playing`. When the state becomes `Playing`, it MUST release every mouse button of `ButtonInput<MouseButton>`, so a button pressed while a menu was open is not held for gameplay afterwards.

#### Scenario: Menu open
- GIVEN `PauseMenuPlugin` and the input adapters, with `PauseState::Paused`
- WHEN the right button is pressed at a voxel, the wheel turns, a digit key is pressed, and the left button is held at a voxel long enough to break it
- THEN no voxel MUST be placed or broken and the hotbar selection MUST NOT change

#### Scenario: Back to playing
- GIVEN the menu closed after being open
- WHEN the right button is pressed at a voxel or a digit key is pressed
- THEN a voxel MUST be placed and the hotbar selection MUST change

#### Scenario: Button held through Resume
- GIVEN the left button pressed while the state is `Paused` and still held
- WHEN the state becomes `Playing` and frames run long enough to break a voxel
- THEN no voxel MUST be broken until the button is released and pressed again

### Requirement: UI configuration colors are sRGB
Every `[f32; 4]` color of the UI configuration (`HudTheme`,
`HudStyleOverride`, `LoadingScreenConfig`, `PickupNotificationConfig`,
`PickupNotificationLayout`, `PickupNotificationAccentBar`,
`PickupNotificationLabel`, `HotbarUiConfig`, `HotbarSlotStyle`,
`CrosshairConfig`, `CrosshairStyle`) MUST be read as non-linear sRGB
components with straight alpha, that is as `Color::srgba(r, g, b, a)`, and
MUST be documented as sRGB.

#### Scenario: A HUD theme color is drawn as sRGB
- GIVEN a `HudTheme` whose `text_color` is `[0.5, 0.25, 0.75, 1.0]`
- WHEN a text element without a color override is rendered
- THEN its `TextColor` MUST be `Color::srgba(0.5, 0.25, 0.75, 1.0)`

#### Scenario: A HUD override color is drawn as sRGB
- GIVEN an element whose `HudStyleOverride::background_color` is
  `[0.1, 0.2, 0.3, 0.4]`
- WHEN it is rendered
- THEN its background MUST be `Color::srgba(0.1, 0.2, 0.3, 0.4)`

#### Scenario: The same palette color looks the same in the HUD and the hotbar
- GIVEN one `[f32; 4]` color used as `HudTheme::foreground_color` and as
  `HotbarUiConfig::slot_color`
- WHEN both are drawn
- THEN the two Bevy colors MUST be equal

#### Scenario: The default HUD keeps its look
- GIVEN the default `HudTheme`
- WHEN its colors are read as sRGB
- THEN each MUST be within 0.001 per channel of the color the previous
  release drew from the linear defaults

### Requirement: Pause menu screens are a sub-state of the pause
`PauseMenuPlugin` MUST add `PausePlugin` when it was not added, and MUST
register `PauseMenuState { Main, Settings }` as a sub-state that exists only
while `PauseState` is `Paused`, with `Main` as its default. Escape while
`Playing` MUST set `PauseState::Paused`, which MUST show the pause menu.
Resume, and Escape on the main screen, MUST set `PauseState::Playing`. The
Settings button MUST set `PauseMenuState::Settings` and Back MUST set
`PauseMenuState::Main`. The cursor MUST be released when `PauseState`
becomes `Paused`. Every automation id of the menu MUST be unchanged.

#### Scenario: Open, settings, back, resume
- GIVEN `PauseMenuPlugin` while playing
- WHEN Escape is pressed, Settings is activated, Back is activated and Resume is activated
- THEN `PauseState` MUST be `Paused` with `PauseMenuState::Main`, then `Paused` with `Settings`, then `Paused` with `Main`, then `Playing` with no `PauseMenuState`

### Requirement: Save request belongs to the settings
`SaveSettingsRequest` MUST be defined in the `settings` module. The pause
menu MUST write it when the player leaves the settings screen, and
`SettingsPlugin` and `PauseMenuPlugin` MUST both register it.

#### Scenario: Back writes the request
- GIVEN `PauseMenuPlugin` on the settings screen
- WHEN Back is activated
- THEN one `settings::SaveSettingsRequest` MUST be written

### Requirement: No pickup notifications from the UI bundle
`UiPlugin` MUST add the crosshair, the loading screen and, with `items`, the
hotbar UI, and MUST NOT add `PickupNotificationPlugin`. A game that wants
notifications MUST add `PickupNotificationPlugin::<I>` for its item type.

#### Scenario: Quick-start bundle
- GIVEN `VoxelPlugin`
- WHEN the app is built
- THEN no pickup notification container MUST be spawned

### Requirement: Mining progress is discarded while gameplay input is stopped
In every `Update` in which `GameplayInputSystems` does not run the mining system of `MiningInputPlugin`, the plugin MUST reset `MiningState` as `stop_mining` does, whatever condition stopped the set.

#### Scenario: Condition becomes false while mining
- GIVEN `MiningInputPlugin`, the left button held at a voxel, and progress above zero
- WHEN a run condition on `GameplayInputSystems` becomes false and `Update` runs
- THEN `MiningState` MUST have no target and zero progress, and the voxel MUST still be solid

#### Scenario: Mining resumes from zero
- GIVEN the progress was discarded that way
- WHEN the condition becomes true again and the button is still held at the same voxel
- THEN the progress MUST start again from zero

### Requirement: Built-in UI behind the `ui` feature
The crate MUST have a Cargo feature `ui`, enabled by default, that is the
only way the crate enables Bevy's `bevy_ui`, `bevy_ui_render`, `bevy_text`
and `bevy_sprite` features and its `ttf-parser` dependency. The module `ui`
and `CraftingUiPlugin` MUST exist only with it. The `automation` feature
MUST imply `ui`. `AutomationId`, `PausePlugin`, `PauseState`,
`SettingsPlugin`, the game-registered settings, `HotbarPlugin` and
`HotbarState` MUST exist without it.

`VoxelPlugin` MUST add `UiPlugin` only with `ui`; without it, `VoxelPlugin`
MUST still build an app with every other plugin it adds.

#### Scenario: Bundle without the UI
- GIVEN the crate built without the `ui` feature
- WHEN an app with `HeadlessPlugins` adds `VoxelPlugin::<DefaultVoxel>`
  and `PausePlugin` and runs one update
- THEN the update MUST succeed and `SfxConfig` MUST exist, and with the
  `items` feature `HotbarState` MUST exist

#### Scenario: No UI stack in the dependency graph
- GIVEN the crate built with `--no-default-features`
- WHEN its normal dependency graph is listed
- THEN it MUST NOT contain `bevy_ui`, `bevy_text`, `taffy` or `cosmic-text`
