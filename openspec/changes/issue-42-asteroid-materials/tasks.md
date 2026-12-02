# Tasks

- [x] 1. `MineralPlacement`, `AsteroidMineral<V>`, `AsteroidClass<V>`, `AsteroidMaterials<V>`, `DEFAULT_MINERAL_NOISE_FREQUENCY`; `DefaultVoxel` defaults equal to the previous fixed distribution.
- [x] 2. `AsteroidGenerator<V = DefaultVoxel>`: `new` for `DefaultVoxel`, `with_materials`, `materials`, `asteroid_class`; seeded class choice, class radius range, rule evaluation with placement.
- [x] 3. Tests: frozen copy of the previous generator and byte comparison for the default and other configurations; weights, radius ranges, placement, custom palette, per-asteroid composition, origin class, empty set.
- [x] 4. `WorldConfig::asteroid_config()`.
- [x] 5. Prelude exports; rustdoc, `README.md`, `CHANGELOG.md`.
- [ ] 6. Compile, run the tests and doctests, format; `verify-report.md`. Left to the coordinator: cargo could not be run in this environment.
