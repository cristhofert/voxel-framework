# Design

## Code configuration, not a resource pack

The request leaves open how a game supplies these values: a "resource pack"
(data and assets the framework loads) or code configuration. This change uses
code: plain resources with public fields and `Default`, like every other
configuration in the crate.

A resource pack was rejected. It needs a file format, a loader, error reporting
for malformed files and a rule for where the files live, and it would be the
first data schema competing with the Rust API, which the consumer guide rules
out. A game that wants its theme in a file can read its own format and insert
the resource; the reverse is not possible.

## New resources instead of new fields

The request suggests a theme on `PauseMenuConfig` and `bar_color` /
`bar_background` on `LoadingScreenConfig`. Both structs have public fields and
no constructor, so games build them with struct literals
(`PauseMenuConfig { font, symbol_font }`); a new field would stop that code
compiling. The values therefore live in two new resources, `PauseMenuTheme`
and `LoadingScreenTheme`, which the plugins initialize when absent. The
systems take them as `Option<Res<_>>` and fall back to the default, so they
still run where they are registered by hand without the plugin.

## A panel entity that is invisible by default

The menu had no card: title and buttons were children of the full-screen
overlay. `panel`, `panel_width` and `corner_radius` need a node to apply to,
so each menu now has one panel between the overlay and its content. The panel
repeats the overlay's layout (centered column, 14 px gap) and defaults to
`Color::NONE`, `Val::Auto` and no padding, so it is as large as its content
and centered, and the default look is unchanged.

Spawning the panel only when the theme asks for one was rejected: two entity
layouts that depend on a color are harder to reason about than one extra
invisible node.

## Fields beyond the request

- `label`: the settings row names were grey (`0.8`) while the values were
  white. One `text` field cannot reproduce both, so `text` is the value and
  `label` the row name.
- `ButtonColors::text`: a light card needs dark text on light buttons and
  light text on dark ones, so the label color belongs to the button colors.
- `panel_padding`: a panel with a background and a width but no padding puts
  the title against its top edge. Zero by default.

## Which buttons are secondary

`button` is the action that leaves the screen the usual way: `Resume` and
`Back`. `secondary_button` is everything else: `Settings`, `Quit` and the
settings arrows. The mapping lives in a private trait implemented by the two
action enums, so the handlers need no extra component on the buttons.

## When the theme is read

At spawn, and in the button handlers when an interaction state changes. A
theme changed while a menu is open restyles a button the next time it is
hovered or pressed and the rest on the next open. Live restyling of an open
menu was left out: themes are normally set once at startup.

## Known limits

- Button sizes (280×52, 200×50, 44×44), font sizes, row widths and gaps are
  still fixed. A `panel_width` narrower than the content lets it overflow.
- `corner_radius` is one value for the panel and all buttons, in logical
  pixels. The loading bar stays square.
- `LoadingScreenConfig` keeps its `[f32; 4]` colors while the new resources
  use `Color`.
- Not verified in a window: tests check the components the systems write, not
  the rendered result. That the default look is unchanged follows from the
  layout rules; it has not been compared on screen.
