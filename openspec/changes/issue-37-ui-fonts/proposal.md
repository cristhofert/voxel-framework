# UI fonts: one shared resource for HUD, hotbar, notifications and loading screen

Request #37: `PauseMenuConfig` takes a font, but the retained HUD, the hotbar
text, the pickup notifications and the loading screen always use the engine
default font. A game wants its own typefaces across the whole interface, with
every font asset decided and loaded by the game.

Scope:

- `UiFonts` resource: `display` and `text` font handles, `#[non_exhaustive]`,
  built with `UiFonts::new(display, text)` or `UiFonts::uniform(font)`. Its
  default is two default handles, which select the engine default font.
- `display` is used by the loading screen title (`LoadingScreenPlugin`).
- `text` is used by retained HUD text (`VoxelHudPlugin`), by the hotbar item
  name, symbols and counts (`HotbarContentPlugin<I>`) and by both lines of a
  pickup notification (`PickupNotificationPlugin<I>`).
- `HudElementDefinition::font(handle)` and `font_override()`: a font for one
  retained HUD element, which takes precedence over `UiFonts::text`.
- A change to `UiFonts` at runtime is applied to the text already on screen.
- Out of scope: a font field on `HudTheme`, `HudStyleOverride`,
  `LoadingScreenConfig`, `LoadingScreenTheme`, `HotbarUiConfig`,
  `HotbarSlotStyle`, `PickupNotificationConfig` or `PickupNotificationLayout`;
  per-plugin or per-line overrides outside the HUD; the pause menu, which
  keeps its fonts in `PauseMenuConfig`; the debug overlay, which keeps the
  engine default font; font sizes; loading or keeping alive the font assets;
  a public way for a game to tag its own text to follow `UiFonts`.

Consumer impact: additive. No existing struct gains a field. With no font
configured, every text has the same `TextFont` as before. The four plugins now
also initialize `UiFonts`; the loading screen, hotbar content and pickup
notification plugins share one `PostUpdate` system, added once per app.
`HudElementDefinition` gains a private field that is skipped by serde, so its
serialized form and `HudElementSnapshot` are unchanged.

Affected modules: `src/ui/fonts.rs` (new), `src/ui/mod.rs`, `src/ui/hud.rs`,
`src/ui/hotbar/content.rs`, `src/prelude.rs`.

Rollback: revert the change, or do not insert `UiFonts` and do not call
`HudElementDefinition::font`.

Substantial because it adds a public resource and a public builder method. SDD
files are maintained directly because the referenced SDD skills are not
installed in this environment.
