# Design

## Where the fix goes

The wrong face comes from Bevy passing `TextFont::weight` instead of the
weight of the file, and from cosmic-text accepting a primary face only at the
exact weight. Neither can be changed from the framework, but the framework
spawns the text, so it can ask for the weight the file has. cosmic-text then
finds the face of the file with a weight difference of 0 on its first path,
before any fallback list.

Rewriting the weight of every text in the app would also fix game text, but
it would overwrite a value the game owns, and it would break a valid Bevy use:
a family with a regular and a bold file, text spawned with the regular handle
and `FontWeight::BOLD` to get the bold face. So only framework text is
changed, and the README tells games what to do with theirs.

## Marker and system

```
spawn site ─► (TextFont, FontWeightFromFile)
                         │
PostUpdate:  apply_ui_fonts ─► apply_font_file_weight ─► UiSystems::Prepare ─► text layout
                         (FontWeightSystems)
```

- `FontWeightFromFile`, a private marker component, goes on each text entity
  spawned by the five plugins with an explicit `TextFont`.
- `apply_font_file_weight` runs in `PostUpdate` in the private set
  `FontWeightSystems`, configured `.before(UiSystems::Prepare)`, so the weight
  is right in the frame the text is laid out. `apply_ui_fonts` runs
  `.before(FontWeightSystems)`, so a font swapped through `UiFonts` gets its
  weight in the same frame. The retained HUD renders in `Update`, before both.
- Each frame it visits the marked text, looks the weight of its font up in a
  `Local` cache keyed by `AssetId<Font>` and writes `TextFont::weight` only
  when it differs, so change detection is not triggered on stable text. A
  font that is not loaded yet is not cached and is tried again next frame.
  `AssetEvent::Modified` and `Removed` drop the cached entry (hot reload).
- An internal `FontWeightPlugin`, added once through
  `register_font_file_weight`, wires the system. The five plugins call it;
  `PauseMenuPlugin` does not add `UiFontsPlugin`, so the weight system cannot
  live there.

## Reading the weight

`font_file_weight(&Font)` does what `fontdb` does when Bevy loads the file:
the face index is the last one of a collection (`ids.last()` in Bevy), the
weight is `OS/2.usWeightClass` read with `ttf-parser`, and a face without an
`OS/2` table is normal. The direct `ttf-parser` dependency is the version
`fontdb` already pulls in. A variable font gets the weight of its default
instance, which is the face Bevy draws.
