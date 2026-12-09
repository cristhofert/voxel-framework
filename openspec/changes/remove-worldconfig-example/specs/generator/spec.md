# Generator — delta for `remove-worldconfig-example`

Adds one requirement to the `generator` capability, next to "World
configuration bridge". Existing requirements are unchanged.

### Requirement: World configuration holds only data the framework reads
`WorldConfig` MUST NOT have an `example` field. A `world.toml` that contains an `example` key MUST still parse, with the key ignored and every other value read as without it. The example configurations `examples/basic_world.toml` and `examples/minetest.toml` MUST parse with `WorldConfig::from_toml_str` and MUST NOT contain an `example` key.

#### Scenario: Old world.toml with an example key
- GIVEN a TOML with `example = "minetest"`, `world_name = "survival"` and `seed = 7`
- WHEN it is parsed with `WorldConfig::from_toml_str`
- THEN parsing MUST succeed, with `world_name` `"survival"` and `seed` `7`

#### Scenario: Example configurations
- GIVEN `examples/basic_world.toml` and `examples/minetest.toml`
- WHEN each is parsed with `WorldConfig::from_toml_str`
- THEN parsing MUST succeed with the `world_name` of its example, and the text MUST NOT contain an `example` key
