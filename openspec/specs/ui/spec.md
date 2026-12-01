# UI Specification

## Purpose

Define the configurable presentation of the framework's default UI
(`src/ui/`): what a game can theme and lay out, and the defaults that keep the
built-in look. Behavior of the pause state machine, cursor handling and
settings rules is specified elsewhere or not yet specified.

Source of truth: this file. Last updated by archive of `menu-loading-theme` on 2026-11-29.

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
