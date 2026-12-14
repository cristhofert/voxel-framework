# UI — delta for `one-ui-color-space`

Adds a requirement on the color space of the `[f32; 4]` colors of the UI
configuration to the `ui` capability. It changes the existing reading of
`HudTheme` and `HudStyleOverride` colors, which were linear. Other existing
requirements are unchanged.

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
