# UI — delta for `font-file-weight`

Adds one requirement to the `ui` capability.

### Requirement: Framework text uses the weight of its font file
Text spawned by `LoadingScreenPlugin`, `VoxelHudPlugin`, `HotbarContentPlugin`, `PickupNotificationPlugin` and `PauseMenuPlugin` MUST have its `TextFont::weight` set to the weight class of the file of its font, before the UI text of the frame is laid out, once that font asset is loaded. Until the asset is loaded the weight MUST stay as spawned. When the font of such text changes, or its asset is reloaded, the weight MUST follow the new file. For a font collection the weight MUST be the one of its last face, the face Bevy uses. A file whose weight cannot be read MUST leave the weight unchanged.

The framework MUST NOT change the weight of text it did not spawn.

#### Scenario: Bold file
- GIVEN framework text spawned with a loaded font whose weight class is 700
- WHEN a frame runs
- THEN its `TextFont::weight` MUST be 700
- AND the face that lays out the text MUST be the face of that file, whatever other fonts are loaded

#### Scenario: Font loaded later
- GIVEN framework text spawned with a handle whose asset is not loaded
- WHEN a frame runs, then the asset is added with weight class 700 and a frame runs
- THEN the weight MUST be 400 after the first frame and 700 after the second

#### Scenario: Font changed
- GIVEN framework text with a 700 file
- WHEN its font is replaced by a 400 file and a frame runs
- THEN its weight MUST be 400

#### Scenario: Text of the game
- GIVEN a text entity of the game with the same 700 font and the default weight
- WHEN a frame runs
- THEN its weight MUST stay 400
