# One color space for UI configuration

Issue #200. The `[f32; 4]` colors of the UI configuration are read in two
different spaces, and some are documented in a third wording:

- `HudTheme` and `HudStyleOverride` are documented as linear and read with
  `Color::linear_rgba`.
- `LoadingScreenConfig`, `PickupNotificationConfig` (and the
  `PickupNotificationLayout` colors that follow its convention) and
  `CrosshairConfig` are documented as "linear sRGB" but read with
  `Color::srgba`.
- `HotbarUiConfig`, `HotbarSlotStyle` and `CrosshairStyle` are documented as
  sRGB and read with `Color::srgba`.

A game with one palette has to convert the same color one way for the HUD
and another way for the rest, field by field, and a wrong guess only shows as
a different color. This is the same family of problem as #85, which made
`VoxelType::color`, `ItemType::color` and `ItemIconPalette` sRGB.

Scope (owner's decision of 2026-12-13): every `[f32; 4]` color of the UI
configuration is non-linear sRGB with straight alpha, documented as such and
read with `Color::srgba`. The fields keep their type. Theme fields that are
already a Bevy `Color` (`PauseMenuTheme`, `LoadingScreenTheme`,
`ButtonColors`, `UiTextShadow`) stay as they are: the type says the space.

- `HudTheme` / `HudStyleOverride` colors are read as sRGB. The default
  `foreground_color` changes from linear `[0.2, 0.8, 1.0, 1.0]` to its sRGB
  equivalent so the default HUD looks the same; the other defaults (white,
  black with alpha) are equal in both spaces.
- The docs of `LoadingScreenConfig`, `PickupNotificationConfig`,
  `PickupNotificationLayout`, `PickupNotificationAccentBar`,
  `PickupNotificationLabel` and `CrosshairConfig` say sRGB, which is how the
  code already reads them. No visible change there.

Not in scope: the `[f32; 4]` color fields outside the UI configuration
(`world.toml` `background_color`, manifests, content attributes) and turning
the arrays into `Color`.

Affected: `src/ui/hud.rs`, `src/ui/mod.rs`, `src/ui/crosshair.rs`,
`src/ui/hotbar.rs` (docs), `docs/hud.md`, README, CHANGELOG.

Consumer impact (breaking in behavior, 0.15.0, source-compatible): a game
that set HUD colors as linear values sees them drawn lighter. To keep the
look, convert them once to sRGB
(`Color::linear_rgba(..).to_srgba().to_f32_array()`), or
pass the palette's sRGB values directly. A game that already converted its
palette to linear only for the HUD drops that conversion. Nothing changes for
the loading screen, notifications, hotbar or crosshair.

Rollback: revert the PR.
