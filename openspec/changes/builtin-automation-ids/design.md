# Design

## Names

Ids are dot-separated, lower case, `<screen>.<element>[.<part>]`, the form
already used by the rustdoc of `AutomationId` (`pause.resume`). A screen's
overlay or root takes the bare screen name (`pause.menu`, `settings.menu`,
`loading.screen`, `hotbar`) so `ui_visible` / `ui_hidden` can wait for the
screen as a whole.

The built-in settings rows use the prefix of the field they write in
`settings.json` (`fov_degrees` → `fov`, `sfx_volume`, `render_distance_chunks`
→ `render_distance`, `sensitivity_pct` → `sensitivity`), not their labels, so
a relabeled row keeps its id. Options the game registers go under
`settings.custom.<key>`, the key the game gave to `SettingDef`, which mirrors
how they are saved (`custom` in the same file) and cannot collide with a
built-in row.

Arrows are `decrease` / `increase`, not `left` / `right` or the glyphs, since
they name what the button does. Hotbar slots count from 0, like
`HotbarState::selected` and `HotbarSlot`.

## Where the components go

- `spawn_btn` takes the id and inserts it with the button, so every menu
  button gets one and none can be forgotten.
- `spawn_slider_row` takes the row prefix and derives its three ids.
- The hotbar, its content extension and the loading screen insert the id next
  to their existing private marker.

No system, schedule or query changes. `AutomationId` is a plain component, so
the only observable difference outside automation is that a game query on
`AutomationId` also sees these entities.

## Why not the HUD, crosshair or notifications

The retained HUD only draws what the game registered; the game owns those
names and can tag them itself if it needs to. The crosshair has no state a
script needs beyond what `ui_list` gives today, and notifications are
transient. They can be added later without touching the names chosen here.
