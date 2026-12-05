# Design

## Code configuration, not a resource pack

The request leaves open whether materials come from data loaded by the
framework or from code. Code was chosen. The crate's rule is that authors
define content in Rust and there is no JSON/config schema competing with the
API, a voxel palette is a Rust type the framework cannot name from a data
file, and a generator must own everything it needs because it runs on worker
threads. A material set is therefore plain owned data (`Vec`s of `Copy`
voxels and numbers) moved into the generator at construction. A game that
wants data files can parse them into `AsteroidMaterials<V>` itself.

## `AsteroidGenerator<V = DefaultVoxel>` with `new` only for `DefaultVoxel`

How `DefaultVoxel` was wired in: the struct was not generic, the four voxels
were named inside a private `determine_mineral`, and the only impl was
`ChunkGenerator<DefaultVoxel>`. Call sites write `AsteroidGenerator` as a
return type (`WorldConfig::build_asteroid_generator`) and
`AsteroidGenerator::new(AsteroidConfig::default())` inside
`Arc::new(..)`, in the crate, in docs and in games.

Making the struct generic must not break either form:

- The default type parameter keeps `AsteroidGenerator` valid in type position.
- Default type parameters do not drive inference in expressions, so a generic
  `new` would leave `V` ambiguous in code that never names the palette.
  `new` therefore lives in `impl AsteroidGenerator<DefaultVoxel>` only, the
  same way `HashMap::new` exists only for the default hasher; the path
  `AsteroidGenerator::new` then has a single candidate and fixes `V`.
- The generic constructor has a different name, `with_materials`, and infers
  `V` from its argument.

`AsteroidConfig` stays non-generic and unchanged (it has public fields and is
built with struct-update syntax downstream, so it gets no new field). The
material set is a second constructor argument instead.

## The existing algorithm, parameterized

The old distribution was already "ordered rules, each with its own noise field
and threshold, falling back to rock". The new model is exactly that with the
constants lifted into data:

| Old constant | New field |
|---|---|
| `DefaultVoxel::RareMineral` etc. | `AsteroidMineral::voxel` |
| `0.55`, `0.30`, `0.20` | `AsteroidMineral::threshold` |
| `+100`, `+200`, `+300` | `AsteroidMineral::seed_offset` |
| frequency `5.0` | `AsteroidMineral::noise_frequency` |
| `DefaultVoxel::Rock` | `AsteroidClass::base` |

Octaves (3), lacunarity (2.0) and gain (0.5) stay fixed constants; nothing
asked for them and each extra knob is one more thing that must never drift.

The request words a rule as `(V, frequency, placement rule)`. The rule exposes
the noise `threshold` rather than a target frequency: the realized fraction
depends on the noise distribution and on the rules listed before, so a
"frequency" field could only be approximate, and the default class could not
be expressed exactly. `MineralFrequencies` remains what it was, documentation.

## Why the default output is byte-identical

- Asteroid centers, seeds and the default radii are computed by the same
  expressions in the same order. With `radius_range: None` the radius bounds
  are the configuration's values themselves, not a recomputation.
- The class choice consumes `hash3(i, 4, 0, per_seed)`. `hash3` is a pure
  function, so reading one more value does not shift any other; the inputs
  `y = 0..=3` used for position and radius are untouched.
- The solid/air decision is the same code; the two branches that used to call
  `determine_mineral` now compute a `solid` flag and share one call.
- The old code sampled all three fields and then compared in priority order.
  The new code samples lazily and returns at the first match. The fields are
  independent pure functions, so the result is the same (and the common case
  is cheaper). `MineralPlacement::Anywhere` never rejects, including for a
  `NaN` fraction.

This is pinned by tests that keep a frozen copy of the previous
`build_asteroids`, `determine_mineral` and `generate` and compare bytes over
chunks at the origin, at each asteroid's center and surface, and in empty
space, for the default and three other configurations.

## Classes

One class per asteroid, stored as an index next to the asteroid's center and
radius, so `generate` does one slice index per claimed voxel. Selection is a
weighted pick over sanitized weights (non-finite or non-positive count as
zero) with `hash3` as the roll; a roll of exactly `1.0` falls to the last
usable class. If nothing is usable the first class is used rather than
panicking: a generator is usually built during startup and a panic there is a
poor way to report a zero weight.

An empty class list yields no asteroids instead of a panic or a `Result`.
`with_materials` stays infallible like `new`, and "no classes, no asteroids"
is a coherent reading.

`origin_class` exists because asteroid 0 is the guaranteed spawn point and a
game usually needs to know what it is made of; without it the spawn kind would
depend on the seed. It is an index because classes have no identity besides
their position in the list. An out-of-range index falls back to the seeded
choice.

`radius_range` is per class as requested. Asteroid spread still derives from
`AsteroidConfig::max_radius`, so adding a range to a class resizes its
asteroids but never moves any, and the layout of a field does not depend on
the material set. The origin asteroid keeps the midpoint rule, applied to its
class's range.

## Placement rule

`MineralPlacement` is expressed as a radial fraction (`dist / radius`, the
distance already computed for the density test). It is the one notion of
"where" the generator already has, it is independent of asteroid size, and it
covers the visible cases: core deposits, crusts, shells. It is an enum so
other rules can be added later.

## `WorldConfig::asteroid_config()`

`build_asteroid_generator()` returns the `DefaultVoxel` generator and cannot
take a material set without becoming generic. Exposing the config conversion
it already performs lets a game write
`AsteroidGenerator::with_materials(config.asteroid_config(), materials)`.

## `MultiGeneratorPlugin`

Not touched. Region dispatch is orthogonal: an `AsteroidGenerator<V>` can be
wrapped in a region generator as before, and per-asteroid classes do not need
regions.

## Known limits

- Thresholds are not frequencies: the fraction a rule yields depends on the
  rules before it, and must be tuned by eye.
- Surface shape, noise and flattening are global, not per class; classes
  differ in material and size only.
- Class weights are probabilities per asteroid, not quotas: a small field can
  miss a class entirely.
- Where two asteroids overlap, the earlier one in the list still claims the
  voxel, whatever the classes.
- A band is measured against the nominal radius, so near the surface the band
  edge does not follow the displaced surface.
- Changing the material set of an existing world changes its unmodified
  chunks on the next load. The framework does not record which set a world
  was generated with.
- Not compiled or run in this environment (cargo could not be used while
  several agents shared the machine); the coordinator runs the checks.
