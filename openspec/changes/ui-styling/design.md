# Design

## New resources, not new fields

`PauseMenuTheme`, `ButtonColors`, `LoadingScreenConfig` and
`LoadingScreenTheme` are public structs without `#[non_exhaustive]`. A new
field breaks every struct literal of them, and the 0.13 line ships additive
changes. Each part of the request therefore gets its own resource, as
`LoadingScreenTheme`, `HotbarSlotStyle` and `PickupNotificationLayout` did
before.

## Text shadow

Bevy 0.18 draws a shadow for UI text from the `TextShadow` component: one
offset copy of the glyphs in one color. It has no outline. A shadow one pixel
down and to the right in a dark color is what makes light text readable over
a bright scene, which is the problem of the request.

One resource for all the text over the scene, because a game wants the same
shadow on every piece of it. Which text gets it is decided by a marker
component, `ShadowedText`, so the rule is visible on the entity and a game can
opt its own text in. Menus and the loading screen are not marked: they have a
background.

`UiTextShadow` is not initialized by any plugin. Absent means no shadow, so
the default look does not change and there is no "disabled" value to invent.
One system, registered once per app by whichever UI plugin is added first,
keeps the entities in step with the resource: it adds the component to newly
marked text, rewrites it on all marked text when the resource changes, and
removes it when the resource is removed. It runs in `PostUpdate` before the UI
is prepared, like the font system, so text spawned in `Update` gets its
shadow before it is first drawn.

## Outlined buttons

`ButtonOutline` is a border width and a color per interaction state, the same
three states as `ButtonColors`. `PauseMenuButtonOutlines` holds one optional
outline for primary buttons and one for secondary buttons, the split
`PauseMenuTheme` already makes. `None` is today's button.

The outline is a node border. The buttons have a fixed width and height, and
Bevy sizes a node including its border, so an outline does not move anything.
It follows `PauseMenuTheme::corner_radius` like the fill does. A button that
is only an outline is an outline plus a transparent `ButtonColors`.

The three button handlers are not changed. A button spawned with an outline
carries its colors in a private component, and one small system sets the
border color when the interaction changes.

## Loading screen layout

`LoadingScreenConfig::title` is today both the title and the first value of
the line that progress overwrites. That stays. `LoadingScreenLayout::heading`
adds a second, permanent line above it; with `None` the tree is the one of
today.

The progress line is worded by `status_format`, a string with `{loaded}`,
`{total}` and `{percent}`. A format string covers a percentage, another
language and a line without numbers with one field. The default is the
current text.

With a heading, the heading takes the display font and the progress line the
text font. Without one, the single line keeps the display font, as today.

Bar width, height and top margin are `Val`, so a bar can be thin and as wide
as a share of the screen.
