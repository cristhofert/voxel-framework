# UI — delta for `issue-37-ui-fonts`

Adds font requirements to the `ui` capability. Existing requirements are
unchanged.

### Requirement: Shared fonts resource
`UiFonts` MUST be a public resource with a `display` and a `text` font handle, available without the `items` feature. `UiFonts::default()` MUST hold two default handles. `UiFonts::new(display, text)` MUST store the two handles as given and `UiFonts::uniform(font)` MUST store the same handle in both fields. `LoadingScreenPlugin`, `VoxelHudPlugin`, `HotbarContentPlugin<I>` and `PickupNotificationPlugin<I>` MUST each initialize `UiFonts` without replacing a resource the game inserted earlier, and adding several of them MUST NOT fail.

#### Scenario: Defaults
- GIVEN `UiFonts::default()`
- WHEN its fields are read
- THEN both MUST equal the default font handle

#### Scenario: Uniform
- GIVEN `UiFonts::uniform(font)`
- WHEN its fields are read
- THEN both MUST equal `font`

#### Scenario: Resource inserted by the game
- GIVEN `UiFonts` inserted before the plugins are added, and the shared registration performed twice
- WHEN a frame runs
- THEN the resource MUST keep the game's handles

### Requirement: Default font is unchanged
With `UiFonts` at its default, or absent when a spawning system is run without its plugin, every text drawn by the four plugins MUST have the same `TextFont` as before this change: the default font handle and the previous size.

#### Scenario: Loading screen
- GIVEN the loading overlay spawned without a `UiFonts` resource, or with the plugin and no font configured
- WHEN the title is read
- THEN its `TextFont` MUST equal `TextFont::from_font_size(32.0)`

#### Scenario: Retained HUD
- GIVEN `VoxelHudPlugin` and one text element
- WHEN a frame runs
- THEN the text MUST have the default font handle and the theme's font size

#### Scenario: Hotbar and notifications
- GIVEN the hotbar content plugin, or a pickup notification with a label, and no font configured
- WHEN the text is read
- THEN every text entity MUST have the default font handle

### Requirement: Font per role
The loading screen title MUST use `UiFonts::display`. Retained HUD text, the hotbar selected name, slot symbols and slot counts, and the item line and the label line of a pickup notification MUST use `UiFonts::text`. Font sizes MUST NOT depend on `UiFonts`.

#### Scenario: Loading title
- GIVEN distinct `display` and `text` handles inserted before `LoadingScreenPlugin`
- WHEN the overlay is spawned
- THEN the title MUST carry the `display` handle at size 32

#### Scenario: Hotbar text
- GIVEN distinct handles and a 14-slot hotbar with content
- WHEN a frame runs
- THEN the name, the 14 symbols and the 14 counts MUST carry the `text` handle

#### Scenario: Notification lines
- GIVEN distinct handles and a layout with a label
- WHEN an item is picked up
- THEN the item line and the label MUST carry the `text` handle at size 18

#### Scenario: HUD text
- GIVEN distinct handles inserted before `VoxelHudPlugin`
- WHEN a text element is rendered
- THEN it MUST carry the `text` handle

### Requirement: HUD element font
`HudElementDefinition::font(handle)` MUST set a font for that element that takes precedence over `UiFonts::text`, and MUST work when `UiFonts` is at its default. `font_override()` MUST return the handle, or `None` when it was not set. Two definitions that differ only in their font MUST NOT be equal. The handle MUST NOT be serialized and MUST NOT be part of `HudElementSnapshot`; a deserialized definition MUST have no font override.

#### Scenario: Precedence
- GIVEN shared fonts and two text elements, one with its own font
- WHEN a frame runs
- THEN the plain element MUST carry `UiFonts::text` and the other its own handle

#### Scenario: Without shared fonts
- GIVEN default `UiFonts` and an element with its own font
- WHEN a frame runs
- THEN the element MUST carry its own handle

#### Scenario: Serialized data
- GIVEN a definition with a font and the same definition without it
- WHEN both are serialized and their snapshots compared
- THEN the JSON and the snapshots MUST be equal, and deserializing MUST give the definition without a font

### Requirement: Fonts changed at runtime
A change to `UiFonts` MUST be applied to the text that is already spawned, not only to text spawned later. The loading screen title, the hotbar text and the visible pickup notifications MUST carry the new handles at the end of the frame in which the resource changed. Retained HUD text without its own font MUST carry the new handle after its next `HudSystemSet::Render` pass, with its element tree kept. Replacing a HUD definition with one that differs only in its font MUST update the text with its element tree kept. Text that the framework did not spawn MUST NOT be changed.

#### Scenario: Loading title
- GIVEN a spawned overlay with the default font
- WHEN `UiFonts` is inserted and a frame runs, and a progress message then replaces the title text
- THEN the title MUST carry the `display` handle at size 32, before and after the progress update

#### Scenario: Notifications
- GIVEN one visible notification with a label and the default font
- WHEN `UiFonts` changes, a frame runs and another item is picked up
- THEN the lines of both notifications MUST carry the new handle

#### Scenario: Hotbar
- GIVEN a count shrunk to fit its slot
- WHEN `UiFonts` changes and a frame runs
- THEN every hotbar text MUST carry the new handle and the count MUST keep its fitted size

#### Scenario: HUD
- GIVEN a plain text element and one with its own font
- WHEN `UiFonts` changes, and `text` is later set back to the default handle
- THEN the plain element MUST follow both changes with the same child entities, and the other MUST keep its own font

#### Scenario: HUD definition replaced
- GIVEN a rendered text element
- WHEN the definition is replaced by one with a font
- THEN the text MUST carry that font and the same child entities MUST remain

#### Scenario: Text of the game
- GIVEN a text entity that the framework did not spawn
- WHEN `UiFonts` changes
- THEN its `TextFont` MUST be unchanged
