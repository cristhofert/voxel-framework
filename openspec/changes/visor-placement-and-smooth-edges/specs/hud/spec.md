# HUD — delta for `visor-placement-and-smooth-edges`

Adds two requirements to the `hud` capability. Existing requirements are
unchanged.

### Requirement: Hotbar placement

`HotbarPlacement` MUST set the distance in logical pixels from the bottom
edge of the window to the bottom of the hotbar's slot row; the held-item
label MUST move with the row. Without the resource the distance MUST be 16.
The resource MUST be read every frame and apply in both HUD modes. A
negative distance MUST count as 0 and a non-finite one as 16.

#### Scenario: Raised hotbar
- GIVEN `HotbarPlacement::new(120.0)` inserted while the game runs
- WHEN the next frame is updated
- THEN the hotbar root MUST be 120 logical pixels above the bottom edge

#### Scenario: Default and invalid values
- GIVEN no `HotbarPlacement`, then `HotbarPlacement::new(-5.0)`, then `HotbarPlacement::new(NaN)`
- WHEN frames are updated
- THEN the hotbar root MUST be at 16, 0 and 16 logical pixels

### Requirement: Smooth edges in perspective

For every node that `HudMode::Visor` draws turned or scaled, the framework
MUST draw untextured backgrounds and square borders with their whole outer
edge blended, at the same position and size as Bevy would draw them. While
any node is drawn in perspective, glyph atlases of smoothed fonts that use
the app's default sampler MUST be sampled linearly, and MUST get the default
sampler back once no node is drawn in perspective. Nodes that are not turned
or scaled, textured nodes and rounded borders MUST be drawn by Bevy
unchanged.

#### Scenario: Only nodes in perspective are smoothed
- GIVEN side panels turned by `side_tilt_deg = 16` and a hotbar with no tilt or curve
- WHEN a frame is updated
- THEN the side panels MUST be among the nodes to smooth, and the hotbar slots and label MUST NOT

#### Scenario: Same shape, edge inside the quad
- GIVEN a background of 50×20 with 2 px border insets
- WHEN it is smoothed with a margin of one pixel
- THEN its quad MUST be 52×22 and the drawn fill MUST still be 46×16

#### Scenario: Border strips
- GIVEN a square border with insets left 2, top 3, right 4, bottom 5 on a 50×50 node
- WHEN it is split into strips
- THEN the strips MUST lie inside the node and cover the border ring exactly once
