# Generator — delta for `neutral-defaults`

Adds requirements for the default voxel palette and the optional asteroid
generator to the `generator` capability. Existing requirements are
unchanged.

### Requirement: Neutral default palette
`DefaultVoxel` MUST be the neutral block palette: Air 0, Grass 1, Dirt 2,
Stone 3, Sand 4, Wood 5, Leaves 6, Gravel 7, Snow 8, Water 9, CoalOre 10,
IronOre 11, Cobblestone 12, Sandstone 13, Planks 14, Brick 15. It MUST be the
default type parameter of `VoxelCorePlugin`, `VoxelPlugin` and
`VoxelContentPlugin`. `DefaultTerrainVoxel` MAY remain as a deprecated alias
of `DefaultVoxel`.

#### Scenario: Byte mapping
- GIVEN the bytes 0 to 15
- WHEN each is decoded with `DefaultVoxel::from_byte`
- THEN they MUST give Air, Grass, Dirt, Stone, Sand, Wood, Leaves, Gravel, Snow, Water, CoalOre, IronOre, Cobblestone, Sandstone, Planks and Brick, and `to_byte` MUST give the byte back

### Requirement: Optional asteroid generator
The asteroid generator, its palette `AsteroidVoxel` (Air 0, Rock 1, IronOre 2,
SiliconCrystal 3, RareMineral 4), its material types and its configuration
MUST compile only with the Cargo feature `asteroid`, which MUST NOT be a
default feature. The prelude MUST NOT re-export asteroid types.
`AsteroidGenerator::new` MUST produce the same chunks as the former
`DefaultVoxel` asteroid field for the same configuration.

#### Scenario: Old palette bytes
- GIVEN the feature `asteroid`
- WHEN `AsteroidVoxel::from_byte` decodes 0 to 4
- THEN it MUST give Air, Rock, IronOre, SiliconCrystal and RareMineral

### Requirement: Asteroid configuration read by the generator
`WorldConfig` MUST NOT hold asteroid settings. `AsteroidConfigToml` MUST read
the `[asteroids]` section of a TOML document (seed, count, min_radius,
max_radius; each missing value takes its default: 42, 20, 15.0, 40.0) and
convert it to an `AsteroidConfig`. A document without `[asteroids]` MUST give
the defaults. A `world.toml` with an `[asteroids]` section MUST still parse
as a `WorldConfig`.

#### Scenario: Section present
- GIVEN `[asteroids]` with `seed = 7` and `count = 3`
- WHEN `AsteroidConfigToml::from_toml_str` parses it and converts it with `to_config`
- THEN the config MUST have seed 7, 3 asteroids and radii 15.0 to 40.0

#### Scenario: Old world.toml
- GIVEN a `world.toml` that still has an `[asteroids]` section
- WHEN `WorldConfig::from_toml_str` parses it
- THEN it MUST succeed and keep its other values
