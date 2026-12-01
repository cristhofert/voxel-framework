# Asteroid generator: custom material sets and per-asteroid composition

Request #42: `AsteroidGenerator` implements `ChunkGenerator<DefaultVoxel>` with
four fixed materials and one hard-coded distribution for every asteroid. A game
with its own voxel palette cannot use it, and cannot have kinds of asteroid
that differ in dominant material and composition.

Scope:

- `AsteroidGenerator<V = DefaultVoxel>`: generic over `V: VoxelType`,
  implementing `ChunkGenerator<V>`. `AsteroidGenerator::new(config)` stays the
  `DefaultVoxel` constructor.
- `AsteroidGenerator::with_materials(config, materials)` for any palette, plus
  `materials()` and `asteroid_class(index)` accessors.
- `AsteroidMaterials<V>`: the list of classes and an optional `origin_class`.
- `AsteroidClass<V>`: `weight`, `base`, ordered `minerals`, optional
  `radius_range`; one class per asteroid, chosen from the seed.
- `AsteroidMineral<V>`: `voxel`, `threshold`, `seed_offset`,
  `noise_frequency`, `placement`.
- `MineralPlacement`: `Anywhere` or `RadialBand { min, max }`.
- `DEFAULT_MINERAL_NOISE_FREQUENCY`.
- `WorldConfig::asteroid_config()`, so the `world.toml` asteroid settings can
  be combined with a custom material set.
- Out of scope: loading material sets from data files or `world.toml`;
  per-class surface noise, shape or flattening; per-class placement of
  asteroids in space; auto-tuning thresholds from target frequencies
  (`MineralFrequencies` stays documentation only); changes to
  `MultiGeneratorPlugin`.

Consumer impact: additive. `AsteroidGenerator` without type arguments still
names the `DefaultVoxel` generator, `AsteroidGenerator::new` and
`AsteroidConfig` are unchanged, and for a given configuration the generated
chunks are byte-identical to the previous release, which existing saved worlds
depend on (unmodified chunks are regenerated on load). No new dependency, no
plugin or system changes.

Affected modules: `src/generator/asteroid.rs`, `src/world/config.rs`,
`src/prelude.rs`.

Rollback: revert the change. Worlds generated with `AsteroidGenerator::new`
are unaffected either way; a world generated with a custom material set needs
that set to regenerate its unmodified chunks.

Substantial because it adds public types and touches a generator. SDD files
are maintained directly because the referenced SDD skills are not installed in
this environment.
