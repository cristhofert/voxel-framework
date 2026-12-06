# Interface styling: text shadow, outlined buttons, loading screen layout

Request #98. A game with its own visual language can express most of it with
the themes and layouts of 0.13.5. Three parts cannot be expressed:

- Text the framework draws over the 3D scene (retained HUD, hotbar,
  pickup notifications) has no shadow, so it is hard to read over bright
  terrain unless a box is put behind it.
- Pause-menu buttons are a fill color per interaction state. A button drawn
  as an outline is not possible.
- The loading screen has one text line, which starts as the title and becomes
  `"Loading... X/Y chunks"`, and a bar of 400 by 20 pixels. A game cannot keep
  its own title above the progress line, word the progress line, or size the
  bar.

Scope:

- `UiTextShadow { offset, color }` resource and the `ShadowedText` marker
  component. While the resource exists, every text entity with the marker has
  a Bevy `TextShadow`. The framework marks the text of the retained HUD, the
  hotbar content and the pickup notifications; a game can mark its own text.
- `PauseMenuButtonOutlines { button, secondary_button }` resource with
  `ButtonOutline { width, normal, hovered, pressed }`: a border per kind of
  button and interaction state, drawn inside the size the button already has.
- `LoadingScreenLayout` resource: an optional heading that stays above the
  progress line, the wording of the progress line with `{loaded}`, `{total}`
  and `{percent}`, font sizes, and the width, height and top margin of the
  bar.
- Out of scope: a true outline around glyphs (Bevy 0.18 has a shadow for UI
  text and no outline); shadow for menu and loading text, which already sit
  on a background; borders for panels, slots or other widgets; images or
  animation on the loading screen; changing any existing theme struct.

Consumer impact: additive. No existing struct gains a field, so struct
literals keep compiling. Without the new resources, or with their defaults,
every screen is drawn exactly as in 0.13.6: `UiTextShadow` is not inserted by
any plugin, and the defaults of the other two resources reproduce the current
look.

Rollback: nothing is saved to disk. Removing the resources restores the
previous look.
