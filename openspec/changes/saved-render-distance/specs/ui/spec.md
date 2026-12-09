# UI — delta for `saved-render-distance`

Modifies the requirement "Configured unload distance is kept" of the `ui`
capability: the comparison is made in whole chunks, and a match keeps the
load distance as well as the unload distance. Its scenario "Same render
distance" is unchanged and still holds. Other requirements are unchanged.

### Requirement: Configured unload distance is kept
When the saved render distance, limited to 4–32, equals the configured load distance in whole chunks (rounded to the nearest count and limited to 4–32, as `PersistedSettings::capture` saves it), `apply` MUST NOT change the load or unload distance. Otherwise the load distance MUST become the saved count times `RENDER_DISTANCE_STEP` and the unload distance the load distance plus `RENDER_DISTANCE_UNLOAD_MARGIN`.

#### Scenario: Same render distance
- GIVEN a configured load distance of 192 with an unload distance of 400, and a file with 12 chunks
- WHEN it is applied
- THEN the unload distance MUST stay 400

#### Scenario: Load distance that is not whole chunks
- GIVEN a configured load distance of 150 with an unload distance of 200, and a file with 9 chunks
- WHEN it is applied
- THEN the load distance MUST stay 150 and the unload distance 200, in `WorldConfig` and `ChunkManager`

#### Scenario: Different render distance
- GIVEN a configured load distance of 150 with an unload distance of 200, and a file with 10 chunks
- WHEN it is applied
- THEN the load distance MUST become 160 and the unload distance 192, in `WorldConfig` and `ChunkManager`
