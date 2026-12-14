//! Procedural asteroid generator, generic over the voxel palette.
//!
//! Available with the Cargo feature `asteroid`, which is off by default. The
//! generator reads its own `[asteroids]` section of a TOML file through
//! [`AsteroidConfigToml`].
//!
//! [`AsteroidGenerator::new`] builds the classic [`AsteroidVoxel`] field.
//! [`AsteroidGenerator::with_materials`] takes an [`AsteroidMaterials`] set
//! for any [`VoxelType`]: one or more [`AsteroidClass`]es, each with its own
//! base voxel, ordered [`AsteroidMineral`] rules and optional radius range.
//!
//! # Algorithm
//!
//! [`AsteroidGenerator`] populates chunks using a density-field approach:
//!
//! 1. **Asteroid placement** — at construction time, [`AsteroidConfig::asteroid_count`]
//!    asteroid centers and radii are derived deterministically from the seed
//!    using [`hash3`] with decorrelated per-component inputs.  No `rand` crate
//!    is involved, which avoids version-drift and guarantees identical output
//!    across platforms.  The first asteroid is always pinned at the world
//!    origin so there is always a guaranteed spawn point.
//!
//! 2. **Surface deformation** — for each voxel candidate the distance to the
//!    nearest asteroid center is computed.  A surface displacement is sampled
//!    from an FBM noise field (using [`fbm`] with configurable octaves,
//!    frequency, and amplitude) evaluated at world-space coordinates normalized
//!    by `2 × radius`.  The density is `radius − dist + surface_displacement`;
//!    voxels with positive density are solid.
//!
//! 3. **Mineral distribution** — every asteroid belongs to one
//!    [`AsteroidClass`], chosen from the seed by class weight.  For a solid
//!    voxel the class's [`AsteroidMineral`] rules are tried in order: each
//!    samples its own FBM field (asteroid seed plus the rule's `seed_offset`)
//!    and claims the voxel when the sample exceeds the rule's `threshold` and
//!    the rule's [`MineralPlacement`] allows that depth.  When no rule claims
//!    the voxel it becomes the class's `base`.  The default class reproduces
//!    the original fixed distribution: seed offsets `+100`, `+200` and `+300`
//!    for rare minerals, silicon crystals and iron ore (see
//!    [`MineralFrequencies`] for the default thresholds), with rock as base.
//!
//! 4. **First-asteroid-wins** — when multiple asteroids overlap, the first one
//!    in the precomputed list claims the voxel.  This keeps the logic O(n) per
//!    voxel and produces seamless asteroid interiors.

use bevy::math::{IVec3, Vec3};

use crate::chunk::CHUNK_SIZE;
use crate::chunk::Chunk;
use crate::content::BlockDefinition;
use crate::noise::{fbm, hash3};
use crate::voxel::VoxelType;

use super::ChunkGenerator;

/// The five-material palette of the asteroid generator.
///
/// This was `DefaultVoxel` before 0.15. It is the default palette of
/// [`AsteroidGenerator`], [`AsteroidClass::default`] and
/// [`AsteroidMaterials::default`]. Worlds saved with the old `DefaultVoxel`
/// load correctly with this type, because the bytes are the same.
///
/// # Byte mapping (persistence contract)
///
/// | Variant | `to_byte` |
/// |---------|-----------|
/// | `Air` | `0` |
/// | `Rock` | `1` |
/// | `IronOre` | `2` |
/// | `SiliconCrystal` | `3` |
/// | `RareMineral` | `4` |
///
/// Do not change these values; doing so breaks any saved chunk data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AsteroidVoxel {
    /// Empty space — not solid, produces no geometry.
    ///
    /// All voxels in a freshly allocated [`crate::chunk::Chunk`] start as
    /// `Air`. Serializes to byte `0`.
    #[default]
    Air,
    /// Common bulk rock — warm grey-brown (`#5966648`).
    ///
    /// The most abundant material in the asteroid generator.
    /// sRGB RGBA: `[0.35, 0.30, 0.28, 1.0]`.
    Rock,
    /// Iron ore deposit — rusty orange.
    ///
    /// Appears as scattered veins inside rock masses.
    /// sRGB RGBA: `[0.55, 0.35, 0.20, 1.0]`.
    IronOre,
    /// Silicon crystal vein — cool blue-violet.
    ///
    /// Typically rarer than iron ore; used as a crafting input.
    /// sRGB RGBA: `[0.40, 0.50, 0.80, 1.0]`.
    SiliconCrystal,
    /// Rare mineral node — vivid teal-green.
    ///
    /// The rarest material; intended for high-value resource mechanics.
    /// sRGB RGBA: `[0.20, 0.85, 0.60, 1.0]`.
    RareMineral,
}

impl VoxelType for AsteroidVoxel {
    #[inline]
    fn name(&self) -> &'static str {
        match self {
            AsteroidVoxel::Air => "Air",
            AsteroidVoxel::Rock => "Rock",
            AsteroidVoxel::IronOre => "Iron Ore",
            AsteroidVoxel::SiliconCrystal => "Silicon Crystal",
            AsteroidVoxel::RareMineral => "Rare Mineral",
        }
    }

    #[inline]
    fn is_solid(&self) -> bool {
        !matches!(self, AsteroidVoxel::Air)
    }

    #[inline]
    fn color(&self) -> [f32; 4] {
        match self {
            AsteroidVoxel::Air => [0.0, 0.0, 0.0, 0.0],
            AsteroidVoxel::Rock => [0.35, 0.30, 0.28, 1.0],
            AsteroidVoxel::IronOre => [0.55, 0.35, 0.20, 1.0],
            AsteroidVoxel::SiliconCrystal => [0.40, 0.50, 0.80, 1.0],
            AsteroidVoxel::RareMineral => [0.20, 0.85, 0.60, 1.0],
        }
    }

    #[inline]
    fn to_byte(&self) -> u8 {
        match self {
            AsteroidVoxel::Air => 0,
            AsteroidVoxel::Rock => 1,
            AsteroidVoxel::IronOre => 2,
            AsteroidVoxel::SiliconCrystal => 3,
            AsteroidVoxel::RareMineral => 4,
        }
    }

    #[inline]
    fn from_byte(byte: u8) -> Self {
        match byte {
            0 => AsteroidVoxel::Air,
            1 => AsteroidVoxel::Rock,
            2 => AsteroidVoxel::IronOre,
            3 => AsteroidVoxel::SiliconCrystal,
            4 => AsteroidVoxel::RareMineral,
            _ => AsteroidVoxel::Air,
        }
    }

    /// Returns the texture array layer index for this voxel.
    ///
    /// Layers align with the loading order in `basic_world`:
    /// - `0` = Air placeholder (grey)
    /// - `1` = Rock (stone.png)
    /// - `2` = IronOre (iron_ore.png)
    /// - `3` = SiliconCrystal (crystal.png)
    /// - `4` = RareMineral (rare_ore.png)
    #[inline]
    fn texture_layer(&self, _face_index: usize) -> u32 {
        match self {
            AsteroidVoxel::Air => 0,
            AsteroidVoxel::Rock => 1,
            AsteroidVoxel::IronOre => 2,
            AsteroidVoxel::SiliconCrystal => 3,
            AsteroidVoxel::RareMineral => 4,
        }
    }
}

impl AsteroidVoxel {
    /// Block definitions of the asteroid palette with its mining data.
    ///
    /// Nothing registers them for you; a game that uses [`AsteroidVoxel`] and
    /// wants this hardness and these mining levels registers them at startup:
    ///
    /// ```rust
    /// use bevy::prelude::*;
    /// use voxel_framework::content::BlockRegistry;
    /// use voxel_framework::generator::asteroid::AsteroidVoxel;
    ///
    /// fn register(mut blocks: ResMut<BlockRegistry<AsteroidVoxel>>) {
    ///     for definition in AsteroidVoxel::block_definitions() {
    ///         blocks.insert_or_replace(definition);
    ///     }
    /// }
    /// ```
    pub fn block_definitions() -> Vec<BlockDefinition<Self>> {
        [
            ("rock", Self::Rock, 3.0, 1),
            ("iron_ore", Self::IronOre, 4.0, 2),
            ("silicon_crystal", Self::SiliconCrystal, 2.5, 1),
            ("rare_mineral", Self::RareMineral, 5.0, 2),
        ]
        .into_iter()
        .map(|(id, voxel, hardness, level)| {
            BlockDefinition::new(id, voxel)
                .hardness(hardness)
                .mining_level(level)
        })
        .collect()
    }
}

/// Approximate volumetric distribution frequencies for each mineral type within
/// a solid asteroid.
///
/// The values are not used as direct probability weights; rather they document
/// the intended proportions that the FBM noise thresholds in
/// the default [`AsteroidClass`] were tuned to produce.  Changing
/// these fields alone has no effect — they are for documentation and future
/// tooling that may auto-tune thresholds to match target frequencies.
///
/// Values represent the fraction of solid voxels expected to contain each
/// mineral.  The sum should be approximately `1.0`.
#[derive(Clone, Debug)]
pub struct MineralFrequencies {
    /// Expected fraction of solid voxels that are rare mineral nodes.
    ///
    /// Default: `0.05` (~5 %).  Achieved by requiring `rare_noise > 0.55`.
    pub rare_mineral: f32,
    /// Expected fraction of solid voxels that are silicon crystal veins.
    ///
    /// Default: `0.15` (~15 %).  Achieved by requiring `crystal_noise > 0.30`.
    pub silicon_crystal: f32,
    /// Expected fraction of solid voxels that are iron ore deposits.
    ///
    /// Default: `0.25` (~25 %).  Achieved by requiring `iron_noise > 0.20`.
    pub iron_ore: f32,
    /// Expected fraction of solid voxels that are common rock (the fallback).
    ///
    /// Default: `0.55` (~55 %).
    pub rock: f32,
}

impl Default for MineralFrequencies {
    fn default() -> Self {
        Self {
            rare_mineral: 0.05,
            silicon_crystal: 0.15,
            iron_ore: 0.25,
            rock: 0.55,
        }
    }
}

/// Configuration for the [`AsteroidGenerator`].
///
/// Controls asteroid count, size distribution, surface noise parameters, and
/// mineral frequencies.  All generation is fully deterministic: the same
/// `AsteroidConfig` always produces the same world.
///
/// Construct via [`AsteroidConfig::default`] and override individual fields:
///
/// ```rust,no_run
/// use voxel_framework::generator::asteroid::AsteroidConfig;
///
/// let config = AsteroidConfig {
///     seed: 42,
///     asteroid_count: 12,
///     min_radius: 15.0,
///     max_radius: 80.0,
///     ..AsteroidConfig::default()
/// };
/// ```
#[derive(Clone, Debug)]
pub struct AsteroidConfig {
    /// Seed for the hash-based pseudo-random number generator.
    ///
    /// Changing the seed produces a completely different asteroid field.
    pub seed: u32,

    /// Number of asteroids to pre-compute and place in the world.
    ///
    /// The first asteroid is always at the origin.  Valid range: `1..`.
    pub asteroid_count: usize,

    /// Minimum asteroid radius in world units.
    ///
    /// Must satisfy `min_radius ≤ max_radius`.  Valid range: `> 0.0`.
    pub min_radius: f32,

    /// Maximum asteroid radius in world units.
    ///
    /// Must satisfy `max_radius ≥ min_radius`.
    pub max_radius: f32,

    /// Number of FBM octaves used for surface deformation.
    ///
    /// More octaves add finer surface detail at the cost of more noise
    /// evaluations per voxel.  Typical range: `2..=6`.  Default: `4`.
    pub noise_octaves: u32,

    /// Base sampling frequency for the surface FBM field.
    ///
    /// Higher values produce a rougher, more pitted surface.  The field is
    /// sampled at world coordinates divided by `2 × radius`, so the actual
    /// spatial frequency scales with asteroid size.  Default: `2.5`.
    pub noise_frequency: f32,

    /// Surface displacement amplitude as a fraction of the asteroid radius.
    ///
    /// A value of `0.34` means the surface can deviate by up to ±34 % of the
    /// radius.  Valid range: `0.0..=1.0`.  Default: `0.34`.
    pub noise_amplitude: f32,

    /// Intended mineral distribution frequencies (documentation only).
    ///
    /// See [`MineralFrequencies`] for details.  The distribution that is
    /// actually generated comes from the [`AsteroidMaterials`] given to
    /// [`AsteroidGenerator::with_materials`].
    pub mineral_frequencies: MineralFrequencies,
}

impl Default for AsteroidConfig {
    fn default() -> Self {
        Self {
            seed: 12345,
            asteroid_count: 8,
            min_radius: 20.0,
            max_radius: 60.0,
            noise_octaves: 4,
            noise_frequency: 2.5,
            noise_amplitude: 0.34,
            mineral_frequencies: MineralFrequencies::default(),
        }
    }
}

/// The `[asteroids]` section of a TOML file such as `world.toml`.
///
/// The generator reads its own section: `WorldConfig` ignores it. Every
/// value is optional and the section itself may be absent.
///
/// | Key | Default | Description |
/// |---|---|---|
/// | `seed` | `42` | `u64` seed truncated to `u32` for the generator |
/// | `count` | `20` | Number of asteroids to place |
/// | `min_radius` | `15.0` | Minimum asteroid radius in world units |
/// | `max_radius` | `40.0` | Maximum asteroid radius in world units |
///
/// ```rust,no_run
/// use voxel_framework::generator::asteroid::AsteroidConfigToml;
///
/// let generator = AsteroidConfigToml::from_file("world.toml")
///     .unwrap_or_default()
///     .build_generator();
/// ```
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct AsteroidConfigToml {
    /// Seed for deterministic asteroid placement. Truncated to `u32` at runtime.
    pub seed: u64,
    /// Number of asteroids to generate. Default: `20`.
    pub count: u32,
    /// Minimum asteroid radius in world units. Default: `15.0`.
    pub min_radius: f32,
    /// Maximum asteroid radius in world units. Default: `40.0`.
    pub max_radius: f32,
}

impl Default for AsteroidConfigToml {
    fn default() -> Self {
        Self {
            seed: 42,
            count: 20,
            min_radius: 15.0,
            max_radius: 40.0,
        }
    }
}

/// The part of a TOML document the asteroid generator reads.
#[derive(serde::Deserialize, Default)]
struct AsteroidsSection {
    #[serde(default)]
    asteroids: AsteroidConfigToml,
}

impl AsteroidConfigToml {
    /// Reads the `[asteroids]` section of a whole TOML document; the defaults
    /// when the document has no such section.
    ///
    /// # Errors
    ///
    /// The document is not valid TOML or a value has the wrong type.
    pub fn from_toml_str(document: &str) -> Result<Self, toml::de::Error> {
        toml::from_str::<AsteroidsSection>(document).map(|section| section.asteroids)
    }

    /// Reads the `[asteroids]` section of the TOML file at `path`.
    ///
    /// # Errors
    ///
    /// The file cannot be read, or [`AsteroidConfigToml::from_toml_str`]
    /// fails on its content.
    pub fn from_file(
        path: impl AsRef<std::path::Path>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        Ok(Self::from_toml_str(&content)?)
    }

    /// The runtime [`AsteroidConfig`]: the seed is truncated to `u32` and the
    /// values the section does not hold (noise octaves, frequency, amplitude)
    /// come from [`AsteroidConfig::default`].
    pub fn to_config(&self) -> AsteroidConfig {
        AsteroidConfig {
            seed: self.seed as u32,
            asteroid_count: self.count as usize,
            min_radius: self.min_radius,
            max_radius: self.max_radius,
            ..AsteroidConfig::default()
        }
    }

    /// An [`AsteroidGenerator`] with the default materials and
    /// [`AsteroidConfigToml::to_config`]. For another material set use
    /// [`AsteroidGenerator::with_materials`] with `to_config()`.
    pub fn build_generator(&self) -> AsteroidGenerator {
        AsteroidGenerator::new(self.to_config())
    }
}

/// Number of FBM octaves used by every mineral noise field.
const MINERAL_OCTAVES: u32 = 3;
/// FBM lacunarity used by every mineral noise field.
const MINERAL_LACUNARITY: f32 = 2.0;
/// FBM gain used by every mineral noise field.
const MINERAL_GAIN: f32 = 0.5;

/// Sampling frequency of a mineral noise field when an [`AsteroidMineral`]
/// does not override it.
///
/// This is the frequency the built-in [`AsteroidVoxel`] distribution uses.
pub const DEFAULT_MINERAL_NOISE_FREQUENCY: f32 = 5.0;

/// Where inside an asteroid an [`AsteroidMineral`] may appear.
///
/// Positions are expressed as a **radial fraction**: the distance from the
/// asteroid center divided by the asteroid radius.  `0.0` is the center and
/// `1.0` is the nominal surface; surface noise can push solid voxels out to
/// `1.0 + AsteroidConfig::noise_amplitude`.
///
/// ```rust
/// use voxel_framework::generator::asteroid::MineralPlacement;
///
/// let core = MineralPlacement::RadialBand { min: 0.0, max: 0.4 };
/// assert!(core.allows(0.2));
/// assert!(!core.allows(0.9));
/// assert!(MineralPlacement::Anywhere.allows(0.9));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum MineralPlacement {
    /// The mineral may appear at any depth.  This is the default.
    #[default]
    Anywhere,
    /// The mineral may appear only where the radial fraction lies in
    /// `min..=max` (both ends inclusive).
    ///
    /// Use `min: 0.0` for a core deposit, or a `max` of `f32::INFINITY` for a
    /// crust that reaches the displaced surface.  A band with `min > max`, or
    /// with a `NaN` bound, never matches.
    RadialBand {
        /// Smallest allowed radial fraction.
        min: f32,
        /// Largest allowed radial fraction.
        max: f32,
    },
}

impl MineralPlacement {
    /// Returns `true` when a voxel at `radial_fraction` (distance from the
    /// asteroid center divided by the asteroid radius) may hold the mineral.
    ///
    /// A `NaN` fraction is only allowed by [`MineralPlacement::Anywhere`].
    #[inline]
    pub fn allows(&self, radial_fraction: f32) -> bool {
        match *self {
            MineralPlacement::Anywhere => true,
            MineralPlacement::RadialBand { min, max } => {
                radial_fraction >= min && radial_fraction <= max
            }
        }
    }
}

/// One mineral rule of an [`AsteroidClass`]: a voxel, how often it appears and
/// where.
///
/// Each rule owns an independent FBM noise field in world space, seeded with
/// the asteroid seed plus [`seed_offset`](Self::seed_offset).  A solid voxel
/// becomes [`voxel`](Self::voxel) when the field's sample there is greater
/// than [`threshold`](Self::threshold) and [`placement`](Self::placement)
/// allows its depth.  Rules are tried in the order they are listed in
/// [`AsteroidClass::minerals`]; the first match wins.
///
/// # Choosing a threshold
///
/// The field's samples lie in `[-1.0, 1.0]`, so the threshold acts as an
/// inverse frequency: a higher threshold gives a rarer mineral, and a
/// threshold of `1.0` or more disables the rule.  The built-in distribution
/// uses `0.55` for roughly 5 % of solid voxels, `0.30` for roughly 15 % and
/// `0.20` for roughly 25 % (each measured after the earlier rules took their
/// share).
///
/// ```rust
/// use voxel_framework::generator::asteroid::{AsteroidMineral, MineralPlacement};
/// use voxel_framework::generator::asteroid::AsteroidVoxel;
///
/// // A rare deposit that only forms near the center.
/// let core_ore = AsteroidMineral::new(AsteroidVoxel::RareMineral, 0.45, 100)
///     .with_placement(MineralPlacement::RadialBand { min: 0.0, max: 0.5 });
/// assert_eq!(core_ore.voxel, AsteroidVoxel::RareMineral);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AsteroidMineral<V: VoxelType> {
    /// Voxel placed where this rule matches.
    pub voxel: V,
    /// Noise value in `[-1.0, 1.0]` the field must exceed.  Higher is rarer.
    pub threshold: f32,
    /// Added (wrapping) to the asteroid seed to seed this rule's noise field.
    ///
    /// Give every rule of a class a different offset; two rules with the same
    /// offset and frequency sample the same field, so their veins coincide.
    pub seed_offset: u32,
    /// Sampling frequency of the noise field in world space.  Higher values
    /// give smaller, more scattered veins.
    ///
    /// Default: [`DEFAULT_MINERAL_NOISE_FREQUENCY`].
    pub noise_frequency: f32,
    /// Depth restriction.  Default: [`MineralPlacement::Anywhere`].
    pub placement: MineralPlacement,
}

impl<V: VoxelType> AsteroidMineral<V> {
    /// Creates a rule that may match at any depth and samples its field at
    /// [`DEFAULT_MINERAL_NOISE_FREQUENCY`].
    pub fn new(voxel: V, threshold: f32, seed_offset: u32) -> Self {
        Self {
            voxel,
            threshold,
            seed_offset,
            noise_frequency: DEFAULT_MINERAL_NOISE_FREQUENCY,
            placement: MineralPlacement::Anywhere,
        }
    }

    /// Returns the rule restricted to `placement`.
    pub fn with_placement(mut self, placement: MineralPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Returns the rule with a different noise sampling frequency.
    pub fn with_noise_frequency(mut self, noise_frequency: f32) -> Self {
        self.noise_frequency = noise_frequency;
        self
    }
}

/// A kind of asteroid: its dominant voxel, its mineral rules and its size.
///
/// An [`AsteroidMaterials`] set holds one or more classes.  Each asteroid of
/// the field is assigned exactly one class, chosen deterministically from the
/// seed with probability proportional to [`weight`](Self::weight).
///
/// `AsteroidClass::<AsteroidVoxel>::default()` is the built-in class: rock
/// with rare mineral, silicon crystal and iron ore veins.
///
/// ```rust
/// use voxel_framework::generator::asteroid::{AsteroidClass, AsteroidMineral};
/// use voxel_framework::generator::asteroid::AsteroidVoxel;
///
/// // Small, iron-dominated asteroids, three times as common as weight 1.0.
/// let metallic = AsteroidClass::new(AsteroidVoxel::IronOre)
///     .with_weight(3.0)
///     .with_mineral(AsteroidMineral::new(AsteroidVoxel::RareMineral, 0.40, 100))
///     .with_radius_range(12.0, 25.0);
/// assert_eq!(metallic.minerals.len(), 1);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct AsteroidClass<V: VoxelType> {
    /// Relative likelihood of an asteroid being of this class.
    ///
    /// Only the ratio between classes matters.  A weight that is zero,
    /// negative or not finite means the class is never chosen from the seed
    /// (it can still be used through [`AsteroidMaterials::origin_class`]).
    /// When no class has a usable weight, every asteroid uses the first class.
    pub weight: f32,
    /// Voxel placed where no mineral rule matches: the dominant material.
    pub base: V,
    /// Mineral rules, tried in order; the first match wins.
    pub minerals: Vec<AsteroidMineral<V>>,
    /// Radius range `(min, max)` in world units for asteroids of this class.
    ///
    /// `None` uses [`AsteroidConfig::min_radius`] and
    /// [`AsteroidConfig::max_radius`].  The two values may be given in either
    /// order; a range with a bound that is not finite and positive is ignored
    /// in favor of the configuration's.  Asteroid *positions* always derive
    /// from [`AsteroidConfig::max_radius`], whatever the class.
    pub radius_range: Option<(f32, f32)>,
}

impl<V: VoxelType> AsteroidClass<V> {
    /// Creates a class made only of `base`, with weight `1.0`, no mineral
    /// rules and the configuration's radius range.
    pub fn new(base: V) -> Self {
        Self {
            weight: 1.0,
            base,
            minerals: Vec::new(),
            radius_range: None,
        }
    }

    /// Returns the class with a different selection weight.
    pub fn with_weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// Returns the class with `mineral` appended to its rules.
    pub fn with_mineral(mut self, mineral: AsteroidMineral<V>) -> Self {
        self.minerals.push(mineral);
        self
    }

    /// Returns the class with its own radius range, in world units.
    pub fn with_radius_range(mut self, min: f32, max: f32) -> Self {
        self.radius_range = Some((min, max));
        self
    }
}

impl Default for AsteroidClass<AsteroidVoxel> {
    /// The built-in class.  A generator using only this class produces chunks
    /// identical to those of [`AsteroidGenerator::new`].
    fn default() -> Self {
        Self {
            weight: 1.0,
            base: AsteroidVoxel::Rock,
            minerals: vec![
                AsteroidMineral::new(AsteroidVoxel::RareMineral, 0.55, 100),
                AsteroidMineral::new(AsteroidVoxel::SiliconCrystal, 0.30, 200),
                AsteroidMineral::new(AsteroidVoxel::IronOre, 0.20, 300),
            ],
            radius_range: None,
        }
    }
}

/// The material set of an asteroid field: every [`AsteroidClass`] an asteroid
/// can belong to.
///
/// Pass it to [`AsteroidGenerator::with_materials`].  The set is plain owned
/// data, so the generator stays `Send + Sync` and never needs the Bevy
/// `World`.
///
/// `AsteroidMaterials::<AsteroidVoxel>::default()` holds the single built-in
/// class.
///
/// ```rust
/// use voxel_framework::generator::asteroid::{
///     AsteroidClass, AsteroidMaterials, AsteroidMineral,
/// };
/// use voxel_framework::generator::asteroid::AsteroidVoxel;
///
/// let materials = AsteroidMaterials::new(vec![
///     AsteroidClass::<AsteroidVoxel>::default().with_weight(4.0),
///     AsteroidClass::new(AsteroidVoxel::IronOre)
///         .with_mineral(AsteroidMineral::new(AsteroidVoxel::RareMineral, 0.35, 100)),
/// ])
/// .with_origin_class(0);
/// assert_eq!(materials.classes.len(), 2);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct AsteroidMaterials<V: VoxelType> {
    /// The classes asteroids are drawn from.
    ///
    /// With an empty list the generator places no asteroids at all.
    pub classes: Vec<AsteroidClass<V>>,
    /// Class index forced on the asteroid at the world origin (asteroid `0`).
    ///
    /// `None`, or an index outside [`classes`](Self::classes), lets the seed
    /// choose like for every other asteroid.  Set it when the spawn asteroid
    /// must be of a known kind.
    pub origin_class: Option<usize>,
}

impl<V: VoxelType> AsteroidMaterials<V> {
    /// Creates a set from `classes`, with the origin asteroid's class chosen
    /// from the seed.
    pub fn new(classes: Vec<AsteroidClass<V>>) -> Self {
        Self {
            classes,
            origin_class: None,
        }
    }

    /// Creates a set with one class, used by every asteroid.
    pub fn single(class: AsteroidClass<V>) -> Self {
        Self::new(vec![class])
    }

    /// Returns the set with the origin asteroid forced to class `index`.
    pub fn with_origin_class(mut self, index: usize) -> Self {
        self.origin_class = Some(index);
        self
    }
}

impl Default for AsteroidMaterials<AsteroidVoxel> {
    /// The built-in material set: one default [`AsteroidClass`].
    fn default() -> Self {
        Self::single(AsteroidClass::default())
    }
}

/// Selection weight actually used for a class: non-finite and non-positive
/// weights count as zero.
#[inline]
fn usable_weight(weight: f32) -> f32 {
    if weight.is_finite() && weight > 0.0 {
        weight
    } else {
        0.0
    }
}

/// Picks a class index for `roll` in `[0.0, 1.0]`, proportionally to the
/// usable class weights.
///
/// Returns `0` when `classes` is empty or no class has a usable weight.
fn pick_class<V: VoxelType>(classes: &[AsteroidClass<V>], roll: f32) -> usize {
    let total: f32 = classes
        .iter()
        .map(|class| usable_weight(class.weight))
        .sum();
    if !total.is_finite() || total <= 0.0 {
        return 0;
    }

    let target = roll * total;
    let mut accumulated = 0.0_f32;
    let mut last_usable = 0;
    for (index, class) in classes.iter().enumerate() {
        let weight = usable_weight(class.weight);
        if weight <= 0.0 {
            continue;
        }
        accumulated += weight;
        last_usable = index;
        if target < accumulated {
            return index;
        }
    }
    // `roll == 1.0` or float rounding: the last selectable class.
    last_usable
}

/// Radius range used for asteroids of a class.
///
/// `None` (and any unusable override) returns the configuration's values
/// untouched, so the default material set keeps the historical radii.
fn class_radius_range(config: &AsteroidConfig, range: Option<(f32, f32)>) -> (f32, f32) {
    match range {
        Some((a, b)) if a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0 => {
            (a.min(b), a.max(b))
        }
        _ => (config.min_radius, config.max_radius),
    }
}

/// Pre-computed asteroid with center position and radius.
#[derive(Clone, Debug)]
struct Asteroid {
    center: Vec3,
    radius: f32,
    /// Per-asteroid seed derived from global seed + index.
    seed: u32,
    /// Y-axis flattening factor in [0.5, 1.0]. 0.5 = flat disk, 1.0 = sphere.
    flatten_y: f32,
    /// Index into `AsteroidMaterials::classes`.
    class: usize,
}

/// Procedural generator that fills the world with asteroid-shaped voxel
/// formations, implementing [`ChunkGenerator<V>`] for any [`VoxelType`].
///
/// See the [module-level documentation](self) for a full description of the
/// generation algorithm.  Asteroid positions, radii and classes are computed
/// once at construction time; subsequent calls to [`ChunkGenerator::generate`]
/// are read-only and safe to call concurrently from multiple worker threads.
///
/// The type parameter defaults to [`AsteroidVoxel`], and
/// [`AsteroidGenerator::new`] exists only for that palette, so existing code
/// that writes `AsteroidGenerator` or `AsteroidGenerator::new(config)` keeps
/// compiling and keeps producing the same chunks.
///
/// # Examples
///
/// The built-in field:
///
/// ```rust,no_run
/// use std::sync::Arc;
/// use voxel_framework::generator::GeneratorResource;
/// use voxel_framework::generator::asteroid::{AsteroidConfig, AsteroidGenerator};
/// use voxel_framework::generator::asteroid::AsteroidVoxel;
///
/// let config = AsteroidConfig { seed: 99, asteroid_count: 5, ..AsteroidConfig::default() };
/// let generator = Arc::new(AsteroidGenerator::new(config));
///
/// // Insert into Bevy as a resource:
/// // app.insert_resource(GeneratorResource::<AsteroidVoxel> { generator });
/// ```
///
/// A custom palette with two kinds of asteroid:
///
/// ```rust
/// use bevy::math::IVec3;
/// use voxel_framework::chunk::Chunk;
/// use voxel_framework::generator::ChunkGenerator;
/// use voxel_framework::generator::asteroid::{
///     AsteroidClass, AsteroidConfig, AsteroidGenerator, AsteroidMaterials, AsteroidMineral,
///     MineralPlacement,
/// };
/// use voxel_framework::voxel::VoxelType;
///
/// #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
/// enum Ore { #[default] Air, Stone, Ice, Metal }
///
/// impl VoxelType for Ore {
///     fn name(&self) -> &'static str { "ore" }
///     fn is_solid(&self) -> bool { !matches!(self, Ore::Air) }
///     fn color(&self) -> [f32; 4] { [0.5, 0.5, 0.5, 1.0] }
///     fn to_byte(&self) -> u8 { *self as u8 }
///     fn from_byte(byte: u8) -> Self {
///         match byte { 1 => Ore::Stone, 2 => Ore::Ice, 3 => Ore::Metal, _ => Ore::Air }
///     }
/// }
///
/// let materials = AsteroidMaterials::new(vec![
///     // Stony asteroids with a metal core, the common kind.
///     AsteroidClass::new(Ore::Stone)
///         .with_weight(3.0)
///         .with_mineral(
///             AsteroidMineral::new(Ore::Metal, 0.10, 100)
///                 .with_placement(MineralPlacement::RadialBand { min: 0.0, max: 0.5 }),
///         ),
///     // Small icy asteroids.
///     AsteroidClass::new(Ore::Ice).with_radius_range(10.0, 20.0),
/// ])
/// .with_origin_class(0);
///
/// let generator = AsteroidGenerator::with_materials(AsteroidConfig::default(), materials);
/// assert_eq!(generator.asteroid_class(0), Some(0));
///
/// let mut chunk = Chunk::<Ore>::new();
/// generator.generate(IVec3::ZERO, &mut chunk);
/// assert!(!chunk.is_empty());
/// ```
pub struct AsteroidGenerator<V: VoxelType = AsteroidVoxel> {
    config: AsteroidConfig,
    materials: AsteroidMaterials<V>,
    asteroids: Vec<Asteroid>,
}

impl AsteroidGenerator<AsteroidVoxel> {
    /// Creates an [`AsteroidGenerator`] for [`AsteroidVoxel`] from the given
    /// [`AsteroidConfig`], using the built-in material set
    /// (`AsteroidMaterials::<AsteroidVoxel>::default()`).
    ///
    /// All `config.asteroid_count` asteroid centers and radii are computed
    /// immediately using [`hash3`]-based pseudo-random generation.  Construction
    /// is O(n) in `asteroid_count` and allocates a single `Vec`; it is fast
    /// enough to run on the main thread at app startup.
    ///
    /// For a given configuration the generated chunks are stable across
    /// releases, because saved worlds only store the chunks a player modified.
    pub fn new(config: AsteroidConfig) -> Self {
        Self::with_materials(config, AsteroidMaterials::default())
    }
}

impl<V: VoxelType> AsteroidGenerator<V> {
    /// Creates an [`AsteroidGenerator`] that builds its asteroids from
    /// `materials`, for any voxel palette.
    ///
    /// Each asteroid is assigned one [`AsteroidClass`] of the set, chosen
    /// from `config.seed` and the asteroid index with probability
    /// proportional to the class weights; the same configuration and
    /// materials always give the same field.  With an empty
    /// [`AsteroidMaterials::classes`] no asteroid is placed and every chunk
    /// stays empty.
    ///
    /// Asteroid positions depend only on `config`, never on the materials.
    /// Changing the materials of an existing saved world changes the voxels
    /// of chunks that were never modified (those are regenerated, not loaded
    /// from disk).
    pub fn with_materials(config: AsteroidConfig, materials: AsteroidMaterials<V>) -> Self {
        let asteroids = Self::build_asteroids(&config, &materials);
        Self {
            config,
            materials,
            asteroids,
        }
    }

    /// Returns a reference to the generator's configuration.
    pub fn config(&self) -> &AsteroidConfig {
        &self.config
    }

    /// Returns the material set the generator was built with.
    pub fn materials(&self) -> &AsteroidMaterials<V> {
        &self.materials
    }

    /// Returns the number of pre-computed asteroids.
    ///
    /// This is `config.asteroid_count`, or `0` when the material set has no
    /// classes.
    pub fn asteroid_count(&self) -> usize {
        self.asteroids.len()
    }

    /// Returns the index into [`AsteroidMaterials::classes`] of the class
    /// assigned to asteroid `asteroid`, or `None` when there is no such
    /// asteroid.  Asteroid `0` is the one at the world origin.
    pub fn asteroid_class(&self, asteroid: usize) -> Option<usize> {
        self.asteroids.get(asteroid).map(|entry| entry.class)
    }

    /// Deterministically generates asteroid positions, radii and classes from
    /// the seed.
    fn build_asteroids(config: &AsteroidConfig, materials: &AsteroidMaterials<V>) -> Vec<Asteroid> {
        if materials.classes.is_empty() {
            return Vec::new();
        }

        let mut asteroids = Vec::with_capacity(config.asteroid_count);

        for i in 0..config.asteroid_count {
            let per_seed = config.seed.wrapping_add(i as u32 * 97 + 1);

            // Class choice uses its own hash input (y = 4), so it does not
            // disturb the position and radius hashes below.
            let forced = if i == 0 {
                materials
                    .origin_class
                    .filter(|&index| index < materials.classes.len())
            } else {
                None
            };
            let class = match forced {
                Some(index) => index,
                None => pick_class(&materials.classes, hash3(i as i32, 4, 0, per_seed)),
            };
            let (min_radius, max_radius) =
                class_radius_range(config, materials.classes[class].radius_range);

            let (center, radius, flatten_y) = if i == 0 {
                // First asteroid always at origin (guaranteed spawn reference point).
                let r = (min_radius + max_radius) * 0.5;
                (Vec3::ZERO, r, 1.0)
            } else {
                // Hash the seed + index for each component.
                // Use different z-values to decorrelate x, y, z, radius, flatten.
                let hx = hash3(i as i32, 0, 0, per_seed);
                let hy = hash3(i as i32, 1, 0, per_seed);
                let hz = hash3(i as i32, 2, 0, per_seed);
                let hr = hash3(i as i32, 3, 0, per_seed);

                // Spread always derives from the configuration, so a class's
                // radius range never moves asteroids.
                let spread_xz = config.max_radius * 10.0;
                let spread_y = config.max_radius * 5.0;

                let x = (hx * 2.0 - 1.0) * spread_xz;
                let y = (hy * 2.0 - 1.0) * spread_y;
                let z = (hz * 2.0 - 1.0) * spread_xz;

                let r = min_radius + hr * (max_radius - min_radius);

                (Vec3::new(x, y, z), r, 1.0_f32)
            };

            asteroids.push(Asteroid {
                center,
                radius,
                seed: per_seed,
                flatten_y,
                class,
            });
        }

        asteroids
    }

    /// Determines the voxel for a solid position of an asteroid of `class`.
    ///
    /// Tries the class's mineral rules in order. Each rule samples its own
    /// FBM field (3 octaves, lacunarity 2.0, gain 0.5) seeded with
    /// `asteroid_seed + seed_offset`; the first rule whose placement allows
    /// `radial_fraction` and whose sample exceeds its threshold wins.
    /// Fields are independent, so sampling them lazily gives the same result
    /// as sampling all of them up front.
    #[inline]
    fn determine_voxel(
        class: &AsteroidClass<V>,
        world_pos: Vec3,
        asteroid_seed: u32,
        radial_fraction: f32,
    ) -> V {
        for mineral in &class.minerals {
            if !mineral.placement.allows(radial_fraction) {
                continue;
            }
            let noise = fbm(
                world_pos.x,
                world_pos.y,
                world_pos.z,
                asteroid_seed.wrapping_add(mineral.seed_offset),
                MINERAL_OCTAVES,
                mineral.noise_frequency,
                MINERAL_LACUNARITY,
                MINERAL_GAIN,
            );
            // FBM returns [-1, 1].
            if noise > mineral.threshold {
                return mineral.voxel;
            }
        }
        class.base
    }
}

impl<V: VoxelType> ChunkGenerator<V> for AsteroidGenerator<V> {
    fn generate(&self, coord: IVec3, chunk: &mut Chunk<V>) {
        let chunk_world = coord.as_vec3() * CHUNK_SIZE as f32;

        for lx in 0..CHUNK_SIZE {
            for ly in 0..CHUNK_SIZE {
                for lz in 0..CHUNK_SIZE {
                    let world_pos =
                        chunk_world + Vec3::new(lx as f32 + 0.5, ly as f32 + 0.5, lz as f32 + 0.5);

                    for asteroid in &self.asteroids {
                        let dx = world_pos.x - asteroid.center.x;
                        let dy = (world_pos.y - asteroid.center.y) / asteroid.flatten_y;
                        let dz = world_pos.z - asteroid.center.z;
                        let dist = (dx * dx + dy * dy + dz * dz).sqrt();

                        // Quick reject: if too far, skip noise calculation.
                        // Max surface extent is radius + radius * amplitude.
                        let max_extent =
                            asteroid.radius + asteroid.radius * self.config.noise_amplitude;
                        if dist > max_extent + 1.0 {
                            continue;
                        }

                        // Voxels deep inside the asteroid (farther than noise can
                        // ever displace the surface inward) are always solid.
                        // This prevents FBM from carving internal cavities that
                        // look like transparent holes from the outside.
                        let inner_solid_radius =
                            asteroid.radius * (1.0 - self.config.noise_amplitude);
                        let solid = if dist < inner_solid_radius {
                            true
                        } else {
                            // Surface band: apply FBM displacement to decide solid vs air.
                            // Normalized coordinates for FBM sampling
                            let norm = world_pos / (asteroid.radius * 2.0);

                            let surface_noise = fbm(
                                norm.x,
                                norm.y,
                                norm.z,
                                asteroid.seed,
                                self.config.noise_octaves,
                                self.config.noise_frequency,
                                2.0, // lacunarity
                                0.5, // gain
                            ) * asteroid.radius
                                * self.config.noise_amplitude;

                            let density = asteroid.radius - dist + surface_noise;
                            density > 0.0
                        };

                        if solid {
                            let voxel = Self::determine_voxel(
                                &self.materials.classes[asteroid.class],
                                world_pos,
                                asteroid.seed,
                                dist / asteroid.radius,
                            );
                            chunk.set(lx, ly, lz, voxel);
                            // First asteroid wins for this voxel position
                            break;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_asteroid_palette_keeps_the_old_bytes() {
        let expected = [
            AsteroidVoxel::Air,
            AsteroidVoxel::Rock,
            AsteroidVoxel::IronOre,
            AsteroidVoxel::SiliconCrystal,
            AsteroidVoxel::RareMineral,
        ];
        for (byte, voxel) in expected.into_iter().enumerate() {
            assert_eq!(AsteroidVoxel::from_byte(byte as u8), voxel, "byte {byte}");
            assert_eq!(voxel.to_byte(), byte as u8);
        }
    }

    #[test]
    fn asteroid_block_definitions_keep_their_mining_data() {
        let definitions = AsteroidVoxel::block_definitions();
        assert_eq!(definitions.len(), 4);
        let rare = definitions
            .iter()
            .find(|d| d.voxel() == AsteroidVoxel::RareMineral)
            .unwrap();
        assert_eq!((rare.hardness_value(), rare.mining_level_value()), (5.0, 2));
    }

    #[test]
    fn the_asteroids_section_is_read_by_the_generator_config() {
        let document = r#"
seed = 99

[asteroids]
seed = 7
count = 3
"#;
        let config = AsteroidConfigToml::from_toml_str(document)
            .unwrap()
            .to_config();
        assert_eq!(config.seed, 7);
        assert_eq!(config.asteroid_count, 3);
        assert_eq!((config.min_radius, config.max_radius), (15.0, 40.0));
    }

    #[test]
    fn a_document_without_an_asteroids_section_gives_the_defaults() {
        assert_eq!(
            AsteroidConfigToml::from_toml_str("seed = 1").unwrap(),
            AsteroidConfigToml::default()
        );
        let example = include_str!("../../examples/basic_world.toml");
        let section = AsteroidConfigToml::from_toml_str(example).unwrap();
        assert_eq!((section.min_radius, section.max_radius), (40.0, 100.0));
    }

    #[test]
    fn deterministic_generation() {
        let config = AsteroidConfig::default();
        let generator = AsteroidGenerator::new(config.clone());

        let coord = IVec3::new(0, 0, 0);

        let mut chunk_a = Chunk::<AsteroidVoxel>::new();
        generator.generate(coord, &mut chunk_a);

        let mut chunk_b = Chunk::<AsteroidVoxel>::new();
        generator.generate(coord, &mut chunk_b);

        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    assert_eq!(
                        chunk_a.get(x, y, z),
                        chunk_b.get(x, y, z),
                        "Voxel mismatch at ({x}, {y}, {z}): generation must be deterministic"
                    );
                }
            }
        }
    }

    #[test]
    fn empty_space_produces_air() {
        let config = AsteroidConfig {
            asteroid_count: 1,
            min_radius: 10.0,
            max_radius: 10.0,
            ..AsteroidConfig::default()
        };
        let generator = AsteroidGenerator::new(config);

        // Chunk very far from the origin asteroid (which is at Vec3::ZERO)
        let coord = IVec3::new(1000, 1000, 1000);
        let mut chunk = Chunk::<AsteroidVoxel>::new();
        generator.generate(coord, &mut chunk);

        assert!(
            chunk.is_empty(),
            "Chunk far from any asteroid should be entirely air"
        );
    }

    #[test]
    fn asteroid_interior_has_solid_voxels() {
        let config = AsteroidConfig {
            asteroid_count: 1,
            min_radius: 30.0,
            max_radius: 30.0,
            ..AsteroidConfig::default()
        };
        let generator = AsteroidGenerator::new(config);

        // Chunk at origin — center of the first asteroid
        let coord = IVec3::new(0, 0, 0);
        let mut chunk = Chunk::<AsteroidVoxel>::new();
        generator.generate(coord, &mut chunk);

        let solid_count = (0..CHUNK_SIZE)
            .flat_map(|x| {
                (0..CHUNK_SIZE).flat_map(move |y| (0..CHUNK_SIZE).map(move |z| (x, y, z)))
            })
            .filter(|&(x, y, z)| chunk.is_solid_at(x, y, z))
            .count();

        assert!(
            solid_count > 0,
            "Chunk at asteroid center should contain solid voxels, but found none"
        );
        // The center of a radius-30 asteroid should have many solid voxels
        assert!(
            solid_count > CHUNK_SIZE * CHUNK_SIZE,
            "Expected substantial solid voxels at asteroid center, got only {solid_count}"
        );
    }

    #[test]
    fn mineral_distribution_has_variety() {
        let config = AsteroidConfig {
            asteroid_count: 1,
            min_radius: 40.0,
            max_radius: 40.0,
            ..AsteroidConfig::default()
        };
        let generator = AsteroidGenerator::new(config);

        // Generate several chunks around the asteroid center to get a good sample
        let mut has_rock = false;
        let mut has_iron = false;
        let mut has_silicon = false;
        let mut has_rare = false;

        for cx in -1..=1 {
            for cy in -1..=1 {
                for cz in -1..=1 {
                    let coord = IVec3::new(cx, cy, cz);
                    let mut chunk = Chunk::<AsteroidVoxel>::new();
                    generator.generate(coord, &mut chunk);

                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                match chunk.get(x, y, z) {
                                    AsteroidVoxel::Rock => has_rock = true,
                                    AsteroidVoxel::IronOre => has_iron = true,
                                    AsteroidVoxel::SiliconCrystal => has_silicon = true,
                                    AsteroidVoxel::RareMineral => has_rare = true,
                                    AsteroidVoxel::Air => {}
                                }
                            }
                        }
                    }
                }
            }
        }

        assert!(has_rock, "Should contain Rock voxels");
        assert!(has_iron, "Should contain IronOre voxels");
        assert!(has_silicon, "Should contain SiliconCrystal voxels");
        assert!(has_rare, "Should contain RareMineral voxels");
    }
}

#[cfg(test)]
mod material_tests {
    use super::*;

    // ------------------------------------------------------------------
    // Frozen copy of the generator as it was before material sets existed.
    //
    // Saved worlds only store modified chunks; everything else is generated
    // again on load, so the default configuration must keep producing these
    // exact voxels. Do not "simplify" this reference to call the new code.
    // ------------------------------------------------------------------

    struct LegacyAsteroid {
        center: Vec3,
        radius: f32,
        seed: u32,
        flatten_y: f32,
    }

    fn legacy_build_asteroids(config: &AsteroidConfig) -> Vec<LegacyAsteroid> {
        let mut asteroids = Vec::with_capacity(config.asteroid_count);

        for i in 0..config.asteroid_count {
            let per_seed = config.seed.wrapping_add(i as u32 * 97 + 1);

            let (center, radius, flatten_y) = if i == 0 {
                let r = (config.min_radius + config.max_radius) * 0.5;
                (Vec3::ZERO, r, 1.0)
            } else {
                let hx = hash3(i as i32, 0, 0, per_seed);
                let hy = hash3(i as i32, 1, 0, per_seed);
                let hz = hash3(i as i32, 2, 0, per_seed);
                let hr = hash3(i as i32, 3, 0, per_seed);

                let spread_xz = config.max_radius * 10.0;
                let spread_y = config.max_radius * 5.0;

                let x = (hx * 2.0 - 1.0) * spread_xz;
                let y = (hy * 2.0 - 1.0) * spread_y;
                let z = (hz * 2.0 - 1.0) * spread_xz;

                let r = config.min_radius + hr * (config.max_radius - config.min_radius);

                (Vec3::new(x, y, z), r, 1.0_f32)
            };

            asteroids.push(LegacyAsteroid {
                center,
                radius,
                seed: per_seed,
                flatten_y,
            });
        }

        asteroids
    }

    fn legacy_determine_mineral(world_pos: Vec3, asteroid_seed: u32) -> AsteroidVoxel {
        let mineral_octaves = 3;
        let mineral_freq = 5.0;
        let lacunarity = 2.0;
        let gain = 0.5;

        let rare_noise = fbm(
            world_pos.x,
            world_pos.y,
            world_pos.z,
            asteroid_seed.wrapping_add(100),
            mineral_octaves,
            mineral_freq,
            lacunarity,
            gain,
        );
        let crystal_noise = fbm(
            world_pos.x,
            world_pos.y,
            world_pos.z,
            asteroid_seed.wrapping_add(200),
            mineral_octaves,
            mineral_freq,
            lacunarity,
            gain,
        );
        let iron_noise = fbm(
            world_pos.x,
            world_pos.y,
            world_pos.z,
            asteroid_seed.wrapping_add(300),
            mineral_octaves,
            mineral_freq,
            lacunarity,
            gain,
        );

        if rare_noise > 0.55 {
            AsteroidVoxel::RareMineral
        } else if crystal_noise > 0.30 {
            AsteroidVoxel::SiliconCrystal
        } else if iron_noise > 0.20 {
            AsteroidVoxel::IronOre
        } else {
            AsteroidVoxel::Rock
        }
    }

    fn legacy_generate(
        config: &AsteroidConfig,
        asteroids: &[LegacyAsteroid],
        coord: IVec3,
        chunk: &mut Chunk<AsteroidVoxel>,
    ) {
        let chunk_world = coord.as_vec3() * CHUNK_SIZE as f32;

        for lx in 0..CHUNK_SIZE {
            for ly in 0..CHUNK_SIZE {
                for lz in 0..CHUNK_SIZE {
                    let world_pos =
                        chunk_world + Vec3::new(lx as f32 + 0.5, ly as f32 + 0.5, lz as f32 + 0.5);

                    for asteroid in asteroids {
                        let dx = world_pos.x - asteroid.center.x;
                        let dy = (world_pos.y - asteroid.center.y) / asteroid.flatten_y;
                        let dz = world_pos.z - asteroid.center.z;
                        let dist = (dx * dx + dy * dy + dz * dz).sqrt();

                        let max_extent = asteroid.radius + asteroid.radius * config.noise_amplitude;
                        if dist > max_extent + 1.0 {
                            continue;
                        }

                        let inner_solid_radius = asteroid.radius * (1.0 - config.noise_amplitude);
                        if dist < inner_solid_radius {
                            let voxel = legacy_determine_mineral(world_pos, asteroid.seed);
                            chunk.set(lx, ly, lz, voxel);
                            break;
                        }

                        let norm = world_pos / (asteroid.radius * 2.0);

                        let surface_noise = fbm(
                            norm.x,
                            norm.y,
                            norm.z,
                            asteroid.seed,
                            config.noise_octaves,
                            config.noise_frequency,
                            2.0,
                            0.5,
                        ) * asteroid.radius
                            * config.noise_amplitude;

                        let density = asteroid.radius - dist + surface_noise;

                        if density > 0.0 {
                            let voxel = legacy_determine_mineral(world_pos, asteroid.seed);
                            chunk.set(lx, ly, lz, voxel);
                            break;
                        }
                    }
                }
            }
        }
    }

    /// Chunk coordinate containing a world position.
    fn chunk_of(world: Vec3) -> IVec3 {
        (world / CHUNK_SIZE as f32).floor().as_ivec3()
    }

    /// Chunks worth comparing for a configuration: around the origin, at the
    /// center of every asteroid, on every asteroid's surface band along each
    /// axis, and a few in empty space.
    fn pinned_coords(asteroids: &[LegacyAsteroid]) -> Vec<IVec3> {
        let mut coords = vec![
            IVec3::new(0, 0, 0),
            IVec3::new(-1, 0, 0),
            IVec3::new(0, -1, 0),
            IVec3::new(1, 1, 1),
            IVec3::new(2, 0, -1),
            IVec3::new(-3, 1, 2),
            IVec3::new(1000, 1000, 1000),
            IVec3::new(-40, 7, 13),
        ];
        for asteroid in asteroids {
            coords.push(chunk_of(asteroid.center));
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                coords.push(chunk_of(asteroid.center + axis * asteroid.radius));
                coords.push(chunk_of(asteroid.center - axis * asteroid.radius));
            }
        }
        coords
    }

    fn for_each_voxel(mut f: impl FnMut(usize, usize, usize)) {
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    f(x, y, z);
                }
            }
        }
    }

    /// Asserts that `generator` matches the frozen legacy generator for
    /// `config`, and returns how many solid voxels were compared.
    fn assert_matches_legacy(config: &AsteroidConfig, generator: &AsteroidGenerator) -> usize {
        let legacy_asteroids = legacy_build_asteroids(config);

        assert_eq!(generator.asteroids.len(), legacy_asteroids.len());
        for (index, (new, old)) in generator
            .asteroids
            .iter()
            .zip(legacy_asteroids.iter())
            .enumerate()
        {
            assert_eq!(new.center, old.center, "center of asteroid {index}");
            assert_eq!(
                new.radius.to_bits(),
                old.radius.to_bits(),
                "radius of asteroid {index}"
            );
            assert_eq!(new.seed, old.seed, "seed of asteroid {index}");
            assert_eq!(
                new.flatten_y.to_bits(),
                old.flatten_y.to_bits(),
                "flatten of asteroid {index}"
            );
            assert_eq!(new.class, 0, "class of asteroid {index}");
        }

        let mut solid = 0;
        for coord in pinned_coords(&legacy_asteroids) {
            let mut expected = Chunk::<AsteroidVoxel>::new();
            legacy_generate(config, &legacy_asteroids, coord, &mut expected);

            let mut actual = Chunk::<AsteroidVoxel>::new();
            generator.generate(coord, &mut actual);

            for_each_voxel(|x, y, z| {
                let want = expected.get(x, y, z);
                let got = actual.get(x, y, z);
                assert_eq!(
                    got.to_byte(),
                    want.to_byte(),
                    "seed {} chunk {coord} voxel ({x}, {y}, {z}): default generation \
                     must stay byte-identical to the pre-material-set generator",
                    config.seed
                );
                if want.is_solid() {
                    solid += 1;
                }
            });
        }
        solid
    }

    #[test]
    fn default_config_is_byte_identical_to_legacy_generator() {
        let config = AsteroidConfig::default();
        let generator = AsteroidGenerator::new(config.clone());
        let solid = assert_matches_legacy(&config, &generator);
        assert!(
            solid > 10_000,
            "the pinned chunks must cover real asteroid volume, got {solid} solid voxels"
        );
    }

    #[test]
    fn other_configs_are_byte_identical_to_legacy_generator() {
        let configs = [
            AsteroidConfig {
                seed: 99,
                asteroid_count: 12,
                ..AsteroidConfig::default()
            },
            AsteroidConfig {
                seed: 7,
                asteroid_count: 5,
                min_radius: 15.0,
                max_radius: 80.0,
                ..AsteroidConfig::default()
            },
            AsteroidConfig {
                seed: u32::MAX - 3,
                asteroid_count: 3,
                min_radius: 10.0,
                max_radius: 10.0,
                noise_octaves: 2,
                noise_frequency: 1.5,
                noise_amplitude: 0.2,
                ..AsteroidConfig::default()
            },
        ];
        for config in configs {
            let generator = AsteroidGenerator::new(config.clone());
            let solid = assert_matches_legacy(&config, &generator);
            assert!(solid > 0, "seed {} compared no solid voxels", config.seed);
        }
    }

    #[test]
    fn explicit_default_materials_are_byte_identical_to_legacy_generator() {
        let config = AsteroidConfig::default();
        let generator = AsteroidGenerator::with_materials(
            config.clone(),
            AsteroidMaterials::single(AsteroidClass::<AsteroidVoxel>::default()),
        );
        assert_matches_legacy(&config, &generator);
    }

    #[test]
    fn default_class_matches_documented_distribution() {
        let class = AsteroidClass::<AsteroidVoxel>::default();
        assert_eq!(class.weight, 1.0);
        assert_eq!(class.base, AsteroidVoxel::Rock);
        assert_eq!(class.radius_range, None);
        assert_eq!(
            class.minerals,
            vec![
                AsteroidMineral {
                    voxel: AsteroidVoxel::RareMineral,
                    threshold: 0.55,
                    seed_offset: 100,
                    noise_frequency: 5.0,
                    placement: MineralPlacement::Anywhere,
                },
                AsteroidMineral {
                    voxel: AsteroidVoxel::SiliconCrystal,
                    threshold: 0.30,
                    seed_offset: 200,
                    noise_frequency: 5.0,
                    placement: MineralPlacement::Anywhere,
                },
                AsteroidMineral {
                    voxel: AsteroidVoxel::IronOre,
                    threshold: 0.20,
                    seed_offset: 300,
                    noise_frequency: 5.0,
                    placement: MineralPlacement::Anywhere,
                },
            ]
        );

        let materials = AsteroidMaterials::<AsteroidVoxel>::default();
        assert_eq!(materials.classes, vec![class]);
        assert_eq!(materials.origin_class, None);
    }

    // ------------------------------------------------------------------
    // Custom palettes and classes
    // ------------------------------------------------------------------

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    enum TestVoxel {
        #[default]
        Air,
        Stone,
        Ice,
        Metal,
    }

    impl VoxelType for TestVoxel {
        fn name(&self) -> &'static str {
            match self {
                TestVoxel::Air => "Air",
                TestVoxel::Stone => "Stone",
                TestVoxel::Ice => "Ice",
                TestVoxel::Metal => "Metal",
            }
        }

        fn is_solid(&self) -> bool {
            !matches!(self, TestVoxel::Air)
        }

        fn color(&self) -> [f32; 4] {
            [1.0, 1.0, 1.0, 1.0]
        }

        fn to_byte(&self) -> u8 {
            match self {
                TestVoxel::Air => 0,
                TestVoxel::Stone => 1,
                TestVoxel::Ice => 2,
                TestVoxel::Metal => 3,
            }
        }

        fn from_byte(byte: u8) -> Self {
            match byte {
                1 => TestVoxel::Stone,
                2 => TestVoxel::Ice,
                3 => TestVoxel::Metal,
                _ => TestVoxel::Air,
            }
        }
    }

    fn single_asteroid_config(radius: f32) -> AsteroidConfig {
        AsteroidConfig {
            asteroid_count: 1,
            min_radius: radius,
            max_radius: radius,
            ..AsteroidConfig::default()
        }
    }

    fn weighted(weights: &[f32]) -> Vec<AsteroidClass<TestVoxel>> {
        weights
            .iter()
            .map(|&weight| AsteroidClass::new(TestVoxel::Stone).with_weight(weight))
            .collect()
    }

    #[test]
    fn generator_is_send_sync_for_custom_palettes() {
        fn assert_generator<V: VoxelType, G: ChunkGenerator<V>>() {}
        assert_generator::<TestVoxel, AsteroidGenerator<TestVoxel>>();
        assert_generator::<AsteroidVoxel, AsteroidGenerator>();
    }

    #[test]
    fn mineral_placement_bands() {
        assert!(MineralPlacement::Anywhere.allows(0.0));
        assert!(MineralPlacement::Anywhere.allows(f32::NAN));
        assert_eq!(MineralPlacement::default(), MineralPlacement::Anywhere);

        let band = MineralPlacement::RadialBand {
            min: 0.25,
            max: 0.5,
        };
        assert!(band.allows(0.25));
        assert!(band.allows(0.5));
        assert!(band.allows(0.3));
        assert!(!band.allows(0.2));
        assert!(!band.allows(0.6));
        assert!(!band.allows(f32::NAN));

        let crust = MineralPlacement::RadialBand {
            min: 0.9,
            max: f32::INFINITY,
        };
        assert!(crust.allows(1.3));
        assert!(!crust.allows(0.5));

        let inverted = MineralPlacement::RadialBand { min: 0.8, max: 0.2 };
        assert!(!inverted.allows(0.5));
    }

    #[test]
    fn pick_class_follows_weights() {
        let classes = weighted(&[1.0, 3.0]);
        assert_eq!(pick_class(&classes, 0.0), 0);
        assert_eq!(pick_class(&classes, 0.2), 0);
        assert_eq!(pick_class(&classes, 0.3), 1);
        assert_eq!(pick_class(&classes, 0.99), 1);
        assert_eq!(pick_class(&classes, 1.0), 1);
    }

    #[test]
    fn pick_class_skips_unusable_weights() {
        let classes = weighted(&[0.0, 2.0, -1.0, f32::NAN, 2.0, f32::INFINITY]);
        assert_eq!(pick_class(&classes, 0.0), 1);
        assert_eq!(pick_class(&classes, 0.4), 1);
        assert_eq!(pick_class(&classes, 0.6), 4);
        // A roll of exactly 1.0 lands on the last usable class, not the last entry.
        assert_eq!(pick_class(&classes, 1.0), 4);
    }

    #[test]
    fn pick_class_without_usable_weights_uses_first_class() {
        assert_eq!(pick_class(&weighted(&[0.0, 0.0]), 0.7), 0);
        assert_eq!(pick_class(&weighted(&[f32::NAN, -2.0]), 0.7), 0);
        assert_eq!(pick_class(&weighted(&[]), 0.7), 0);
        assert_eq!(pick_class(&weighted(&[5.0]), 0.7), 0);
    }

    #[test]
    fn class_radius_range_falls_back_to_config() {
        let config = AsteroidConfig {
            min_radius: 20.0,
            max_radius: 60.0,
            ..AsteroidConfig::default()
        };
        assert_eq!(class_radius_range(&config, None), (20.0, 60.0));
        assert_eq!(class_radius_range(&config, Some((5.0, 9.0))), (5.0, 9.0));
        assert_eq!(class_radius_range(&config, Some((9.0, 5.0))), (5.0, 9.0));
        assert_eq!(class_radius_range(&config, Some((0.0, 9.0))), (20.0, 60.0));
        assert_eq!(class_radius_range(&config, Some((-1.0, 9.0))), (20.0, 60.0));
        assert_eq!(
            class_radius_range(&config, Some((5.0, f32::NAN))),
            (20.0, 60.0)
        );
        assert_eq!(
            class_radius_range(&config, Some((5.0, f32::INFINITY))),
            (20.0, 60.0)
        );
    }

    #[test]
    fn empty_material_set_generates_nothing() {
        let generator = AsteroidGenerator::with_materials(
            AsteroidConfig::default(),
            AsteroidMaterials::<TestVoxel>::new(Vec::new()),
        );
        assert_eq!(generator.asteroid_count(), 0);
        assert_eq!(generator.asteroid_class(0), None);

        let mut chunk = Chunk::<TestVoxel>::new();
        generator.generate(IVec3::ZERO, &mut chunk);
        assert!(chunk.is_empty());
    }

    #[test]
    fn class_without_minerals_is_made_of_its_base() {
        let generator = AsteroidGenerator::with_materials(
            single_asteroid_config(30.0),
            AsteroidMaterials::single(AsteroidClass::new(TestVoxel::Ice)),
        );

        let mut chunk = Chunk::<TestVoxel>::new();
        generator.generate(IVec3::ZERO, &mut chunk);

        let mut solid = 0;
        for_each_voxel(|x, y, z| {
            let voxel = chunk.get(x, y, z);
            assert!(
                voxel == TestVoxel::Ice || voxel == TestVoxel::Air,
                "unexpected {voxel:?} at ({x}, {y}, {z})"
            );
            if voxel == TestVoxel::Ice {
                solid += 1;
            }
        });
        assert!(solid > 0);
    }

    #[test]
    fn materials_do_not_change_asteroid_shape() {
        let config = AsteroidConfig::default();
        let default_generator = AsteroidGenerator::new(config.clone());
        let custom_generator = AsteroidGenerator::with_materials(
            config,
            AsteroidMaterials::new(vec![
                AsteroidClass::new(TestVoxel::Stone).with_mineral(AsteroidMineral::new(
                    TestVoxel::Metal,
                    0.1,
                    7,
                )),
                AsteroidClass::new(TestVoxel::Ice).with_weight(2.0),
            ]),
        );

        for (default_asteroid, custom_asteroid) in default_generator
            .asteroids
            .iter()
            .zip(custom_generator.asteroids.iter())
        {
            assert_eq!(default_asteroid.center, custom_asteroid.center);
            assert_eq!(default_asteroid.radius, custom_asteroid.radius);
            assert_eq!(default_asteroid.seed, custom_asteroid.seed);
        }

        for coord in [
            IVec3::new(0, 0, 0),
            IVec3::new(2, 0, 0),
            IVec3::new(0, -3, 0),
            IVec3::new(-2, 1, 1),
        ] {
            let mut default_chunk = Chunk::<AsteroidVoxel>::new();
            default_generator.generate(coord, &mut default_chunk);
            let mut custom_chunk = Chunk::<TestVoxel>::new();
            custom_generator.generate(coord, &mut custom_chunk);

            for_each_voxel(|x, y, z| {
                assert_eq!(
                    default_chunk.is_solid_at(x, y, z),
                    custom_chunk.is_solid_at(x, y, z),
                    "solidity differs in chunk {coord} at ({x}, {y}, {z})"
                );
            });
        }
    }

    #[test]
    fn always_matching_mineral_replaces_the_base() {
        // A threshold below the noise range always matches.
        let generator = AsteroidGenerator::with_materials(
            single_asteroid_config(30.0),
            AsteroidMaterials::single(
                AsteroidClass::new(TestVoxel::Stone)
                    .with_mineral(AsteroidMineral::new(TestVoxel::Metal, -2.0, 1))
                    .with_mineral(AsteroidMineral::new(TestVoxel::Ice, -2.0, 2)),
            ),
        );

        let mut chunk = Chunk::<TestVoxel>::new();
        generator.generate(IVec3::ZERO, &mut chunk);

        let mut solid = 0;
        for_each_voxel(|x, y, z| {
            let voxel = chunk.get(x, y, z);
            // The first rule wins; the second rule and the base never show.
            assert!(voxel == TestVoxel::Metal || voxel == TestVoxel::Air);
            if voxel == TestVoxel::Metal {
                solid += 1;
            }
        });
        assert!(solid > 0);
    }

    #[test]
    fn unreachable_threshold_disables_a_mineral() {
        let generator = AsteroidGenerator::with_materials(
            single_asteroid_config(30.0),
            AsteroidMaterials::single(
                AsteroidClass::new(TestVoxel::Stone).with_mineral(AsteroidMineral::new(
                    TestVoxel::Metal,
                    1.0,
                    1,
                )),
            ),
        );

        let mut chunk = Chunk::<TestVoxel>::new();
        generator.generate(IVec3::ZERO, &mut chunk);

        for_each_voxel(|x, y, z| {
            assert_ne!(chunk.get(x, y, z), TestVoxel::Metal);
        });
    }

    #[test]
    fn radial_band_confines_a_mineral_to_its_depth() {
        let radius = 40.0_f32;
        let band_max = 0.3_f32;
        let generator = AsteroidGenerator::with_materials(
            single_asteroid_config(radius),
            AsteroidMaterials::single(AsteroidClass::new(TestVoxel::Stone).with_mineral(
                AsteroidMineral::new(TestVoxel::Metal, -2.0, 1).with_placement(
                    MineralPlacement::RadialBand {
                        min: 0.0,
                        max: band_max,
                    },
                ),
            )),
        );

        // The chunk at the origin lies fully inside the always-solid core of a
        // radius-40 asteroid (farthest voxel is ~26.8 units from the center,
        // the core reaches 26.4; a few corner voxels sit in the surface band).
        let mut chunk = Chunk::<TestVoxel>::new();
        generator.generate(IVec3::ZERO, &mut chunk);

        let mut metal = 0;
        let mut stone = 0;
        for_each_voxel(|x, y, z| {
            let pos = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
            let fraction = pos.length() / radius;
            if (fraction - band_max).abs() < 1e-3 {
                return; // too close to the band edge to predict in a test
            }
            let voxel = chunk.get(x, y, z);
            if fraction < band_max {
                assert_eq!(
                    voxel,
                    TestVoxel::Metal,
                    "inside the band at ({x}, {y}, {z})"
                );
                metal += 1;
            } else {
                assert_ne!(
                    voxel,
                    TestVoxel::Metal,
                    "outside the band at ({x}, {y}, {z})"
                );
                if voxel == TestVoxel::Stone {
                    stone += 1;
                }
            }
        });
        assert!(metal > 0, "the band must contain voxels");
        assert!(
            stone > 0,
            "voxels outside the band must fall back to the base"
        );
    }

    #[test]
    fn classes_are_assigned_per_asteroid_and_deterministically() {
        let config = AsteroidConfig {
            asteroid_count: 64,
            ..AsteroidConfig::default()
        };
        let materials = AsteroidMaterials::new(vec![
            AsteroidClass::new(TestVoxel::Stone),
            AsteroidClass::new(TestVoxel::Ice),
            AsteroidClass::new(TestVoxel::Metal).with_weight(0.0),
        ]);

        let first = AsteroidGenerator::with_materials(config.clone(), materials.clone());
        let second = AsteroidGenerator::with_materials(config.clone(), materials.clone());
        assert_eq!(first.asteroid_count(), 64);
        assert_eq!(first.materials(), &materials);

        let mut counts = [0usize; 3];
        for index in 0..64 {
            let class = first.asteroid_class(index).expect("asteroid exists");
            assert_eq!(Some(class), second.asteroid_class(index));
            counts[class] += 1;
        }
        assert_eq!(first.asteroid_class(64), None);

        assert!(
            counts[0] > 0,
            "equal weights should both be drawn: {counts:?}"
        );
        assert!(
            counts[1] > 0,
            "equal weights should both be drawn: {counts:?}"
        );
        assert_eq!(counts[2], 0, "a zero-weight class is never drawn");

        // A different seed gives a different assignment.
        let other = AsteroidGenerator::with_materials(
            AsteroidConfig {
                seed: config.seed.wrapping_add(1),
                ..config
            },
            materials,
        );
        assert!(
            (0..64).any(|index| other.asteroid_class(index) != first.asteroid_class(index)),
            "class assignment must depend on the seed"
        );
    }

    #[test]
    fn each_asteroid_uses_only_its_class_composition() {
        let config = AsteroidConfig {
            asteroid_count: 24,
            ..AsteroidConfig::default()
        };
        let generator = AsteroidGenerator::with_materials(
            config,
            AsteroidMaterials::new(vec![
                AsteroidClass::new(TestVoxel::Stone),
                AsteroidClass::new(TestVoxel::Ice),
            ]),
        );

        let mut checked = [false; 2];
        for (index, asteroid) in generator.asteroids.iter().enumerate() {
            // Skip asteroids close enough to another one that the other could
            // claim voxels of this asteroid's center chunk.
            let overlapped = generator
                .asteroids
                .iter()
                .enumerate()
                .any(|(other_index, other)| {
                    other_index != index
                        && other.center.distance(asteroid.center)
                            < other.radius * 1.4 + asteroid.radius * 1.4 + 32.0
                });
            if overlapped {
                continue;
            }

            let expected = [TestVoxel::Stone, TestVoxel::Ice][asteroid.class];
            let mut chunk = Chunk::<TestVoxel>::new();
            generator.generate(chunk_of(asteroid.center), &mut chunk);

            let mut solid = 0;
            for_each_voxel(|x, y, z| {
                let voxel = chunk.get(x, y, z);
                if voxel != TestVoxel::Air {
                    assert_eq!(voxel, expected, "asteroid {index}");
                    solid += 1;
                }
            });
            assert!(solid > 0, "asteroid {index} center chunk should be solid");
            checked[asteroid.class] = true;
        }
        assert!(
            checked[0] && checked[1],
            "both classes should have been checked: {checked:?}"
        );
    }

    #[test]
    fn origin_class_is_forced_only_when_valid() {
        let classes = vec![
            AsteroidClass::new(TestVoxel::Stone),
            AsteroidClass::new(TestVoxel::Ice).with_weight(0.0),
        ];
        let config = AsteroidConfig {
            asteroid_count: 16,
            ..AsteroidConfig::default()
        };

        // Class 1 has no weight, so only the forced origin can use it.
        let forced = AsteroidGenerator::with_materials(
            config.clone(),
            AsteroidMaterials::new(classes.clone()).with_origin_class(1),
        );
        assert_eq!(forced.asteroid_class(0), Some(1));
        for index in 1..16 {
            assert_eq!(forced.asteroid_class(index), Some(0));
        }

        let mut chunk = Chunk::<TestVoxel>::new();
        forced.generate(IVec3::ZERO, &mut chunk);
        assert_eq!(chunk.get(0, 0, 0), TestVoxel::Ice);

        // An index outside the set is ignored instead of panicking.
        let out_of_range = AsteroidGenerator::with_materials(
            config,
            AsteroidMaterials::new(classes).with_origin_class(9),
        );
        assert_eq!(out_of_range.asteroid_class(0), Some(0));
    }

    #[test]
    fn class_radius_range_sizes_asteroids_without_moving_them() {
        let config = AsteroidConfig {
            asteroid_count: 16,
            ..AsteroidConfig::default()
        };
        let reference = AsteroidGenerator::new(config.clone());
        let small = AsteroidGenerator::with_materials(
            config,
            AsteroidMaterials::single(
                AsteroidClass::new(TestVoxel::Stone).with_radius_range(5.0, 6.0),
            ),
        );

        assert_eq!(small.asteroids[0].radius, 5.5);
        for (index, (asteroid, original)) in small
            .asteroids
            .iter()
            .zip(reference.asteroids.iter())
            .enumerate()
        {
            assert!(
                (5.0..=6.0).contains(&asteroid.radius),
                "asteroid {index} radius {}",
                asteroid.radius
            );
            assert_eq!(asteroid.center, original.center, "asteroid {index} moved");
        }
    }
}
