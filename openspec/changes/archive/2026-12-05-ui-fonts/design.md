# Design

## One shared resource instead of a font field per config

The request suggests `font: Handle<Font>` on `HudStyleOverride`,
`HotbarUiConfig`, `PickupNotificationConfig` and `LoadingScreenConfig`, and
optionally one `UiFonts { display, text }` resource. The config structs have
public fields and are not `#[non_exhaustive]`, and the repository itself holds
full struct literals of `HudTheme`, `HudStyleOverride`,
`PickupNotificationLayout` and `LoadingScreenTheme` (tests and rustdoc), so a
new field on any of them would break code that builds them the same way.
`HudTheme` and `HudStyleOverride` also derive `Serialize` and `Deserialize`,
which an asset handle does not support.

As with `PauseMenuTheme`, `LoadingScreenTheme`, `PickupNotificationLayout` and
`HotbarSlotStyle`, the option lives in a new resource. One resource covers the
four plugins because the request is "the game's typefaces across the whole
interface": two roles are enough for what the framework draws today.

`UiFonts` is `#[non_exhaustive]`, with `new` and `uniform` constructors and
public fields, so a role can be added later without repeating this problem.
It lives in `src/ui/fonts.rs`, outside the `items` gate, because the loading
screen and the retained HUD exist without that feature.

## Roles

- `display`: the loading screen title, the only large, short text the
  framework draws outside the pause menu.
- `text`: retained HUD text, hotbar name, symbols and counts, and both lines
  of a pickup notification.

Sizes stay where they were (constants, `HudTheme::font_size`,
`HudStyleOverride::font_size`). The hotbar still shrinks long counts assuming
one em per digit, which holds for the engine default font and for any font
whose digits are not wider than one em.

## Per-element override only in the HUD

`HudElementDefinition` has private fields and builder methods, so it is the
one place where an override is additive: `font(handle)` and `font_override()`.
The field is `#[serde(skip)]` and is left out of `HudElementSnapshot`: a
handle is a runtime asset reference, the snapshot struct has public fields,
and the snapshot is documented as a deterministic inspection tool. The field
does take part in `PartialEq`, so `HudRegistry::insert_or_replace` treats a
definition that differs only in its font as a real replacement.

The hotbar, the notifications and the loading screen have no such additive
place, so they only follow the shared resource. A game that needs different
fonts there can be served later by a new field on `UiFonts`.

## A runtime change reaches existing text

Two choices were possible: read `UiFonts` only when text is spawned, or also
apply it to text already on screen. The second was taken. The loading overlay
and the hotbar text are spawned on `Startup`, and a game typically builds its
handles in a `Startup` system of its own (it needs the `AssetServer`); with
spawn-time reading only, the result would depend on the order of two `Startup`
systems. Applying changes removes that ordering requirement and also lets a
game swap fonts while it runs.

Mechanism outside the HUD:

- Framework text carries a private `UiFontRole` component (`Display` or
  `Text`) and is spawned with the font of its role, so text spawned after the
  resource is set (every notification) is right from its first frame.
- One system, `apply_ui_fonts`, runs in `PostUpdate` before
  `UiSystems::Prepare`. It returns early unless `UiFonts` changed, and then
  writes the handle of each tagged text that differs. Only the `font` field is
  written, so sizes fitted by the hotbar are kept.
- The system and `init_resource::<UiFonts>()` are in a private plugin added
  through `register_ui_fonts`, which checks `is_plugin_added`, so the three
  plugins that call it add the system once.
- The spawning systems take `Option<Res<UiFonts>>` and fall back to the
  default handle, like `LoadingScreenTheme`, so they still run without their
  plugin.

Mechanism in the HUD: the retained renderer already rewrites `TextFont` from
resolved state, so the font is part of that state instead of a tagged
component. `ResolvedHudStyle` gained a `font` handle, filled after
`resolve_hud` by `apply_hud_fonts` (element override, else `UiFonts::text`).
`render_hud_entities` no longer returns early when `UiFonts` changed; the
resolved fingerprint then differs for the affected elements and only their
text children are rewritten. `VoxelHudPlugin` only initializes the resource;
it does not need the shared system. `resolve_hud` and `resolve_style` keep
their signatures.

## Not changed

- The pause menu keeps `PauseMenuConfig::font` and `symbol_font`. Its default
  is the embedded NotoSans font, not the engine default, and it needs a second
  font for symbols; folding it into `UiFonts` would change what an unset font
  means there.
- The debug overlay keeps the engine default font. It is a development tool
  and was not part of the request.

## Known limits

- `UiFontRole` is private: a game cannot tag its own text to follow
  `UiFonts`. It reads the resource and sets `TextFont` itself.
- Only two roles, and no per-plugin override outside the HUD.
- The framework stores handles only. A handle whose asset is not loaded yet
  behaves as Bevy defines for any `TextFont`.
- An element font set on a non-text HUD presentation has no effect.
- A definition rebuilt from serialized data or from a snapshot has no font
  override; the game sets it again.
- Written without compiling or running (cargo was not available to this
  step). The fonts have only been checked through the `TextFont` handles
  asserted in tests; nobody has looked at real typefaces in a window yet.
