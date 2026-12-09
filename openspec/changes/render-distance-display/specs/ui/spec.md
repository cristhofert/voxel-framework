# UI — delta for `render-distance-display`

Adds one requirement to the `ui` capability. Existing requirements are
unchanged.

### Requirement: Render distance shown as saved
The settings screen MUST show the render distance as the load distance of `WorldConfig` in whole chunks, rounded to the nearest count and limited to 4–32, which is the value `PersistedSettings::capture` saves. Odd counts MUST be shown as they are. The render distance arrows MUST set the load distance to the next even count above (increase) or below (decrease) the shown one, limited to 4–32. Opening the screen MUST NOT change the load distance.

#### Scenario: Default load distance
- GIVEN `WorldConfig::default()`, with a load distance of 150 world units
- WHEN the settings screen opens
- THEN it MUST show `9 chunks`, and `capture` MUST save 9

#### Scenario: Arrows from odd and even counts
- GIVEN load distances of 150, 8 × 16, 31 × 16, 5 × 16, 32 × 16 and 4 × 16 world units
- WHEN the increase or decrease arrow is pressed
- THEN 150 MUST become 10 or 8 chunks, 8 chunks MUST become 10 or 6, 31 MUST increase to 32, 5 MUST decrease to 4, and 32 and 4 MUST stay at their limit
