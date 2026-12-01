# UI Specification

## Purpose

Define the configurable presentation of the framework's default UI
(`src/ui/`): what a game can theme and lay out, and the defaults that keep the
built-in look. Behavior of the pause state machine, cursor handling and
settings rules is specified elsewhere or not yet specified.

Source of truth: this file. Last updated by archive of `pickup-notification-options` on 2026-11-30.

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
