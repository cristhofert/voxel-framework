//! World manifest — serialised snapshot of all world configuration.
//!
//! Written to `{world_dir}/world.json` on first startup. The file is
//! self-describing: a reader can determine the voxel palette, item palette,
//! drop overrides, crafting recipes, audio, and key player parameters without
//! parsing any game code.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::SfxConfig;
use crate::content::{
    BlockDropRegistry, BlockRegistry, DEFAULT_HARDNESS, DEFAULT_MINING_LEVEL, ItemRegistry,
};
use crate::crafting::CraftingRegistry;
use crate::items::inventory::ItemType;
use crate::player::PlayerConfig;
use crate::voxel::VoxelType;
use crate::world::config::WorldConfig;
use crate::world::persistence::WorldDataDir;

// ─── Palette entry types ──────────────────────────────────────────────────────

/// One entry in the voxel palette section of the manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoxelPaletteEntry {
    pub byte: u8,
    pub name: String,
    pub color: [f32; 4],
    pub hardness: f32,
    pub mining_level: u8,
    pub alpha: f32,
    pub is_solid: bool,
}

/// One entry in the item palette section of the manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemEntry {
    pub byte: u8,
    pub name: String,
    pub color: [f32; 4],
    pub tool_level: u8,
    pub tool_speed: f32,
}

/// One crafting recipe.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeEntry {
    pub name: String,
    pub inputs: Vec<(u8, u32)>,  // (item_byte, count)
    pub outputs: Vec<(u8, u32)>, // (item_byte, count)
}

/// One explicit drop override (identity drops are implicit — not listed).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DropEntry {
    pub voxel_byte: u8,
    pub item_byte: u8,
    pub min_count: u32,
    pub max_count: u32,
    #[serde(default = "default_drop_chance")]
    pub chance: f32,
}

fn default_drop_chance() -> f32 {
    1.0
}

// ─── WorldManifest ────────────────────────────────────────────────────────────

/// Root world manifest — written to `world.json` on first startup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldManifest {
    pub schema_version: u32,
    pub world_name: String,
    pub seed: u64,
    pub spawn_position: [f32; 3],
    pub load_distance: f32,
    pub unload_distance: f32,
    pub voxel_type: String,
    pub voxel_palette: Vec<VoxelPaletteEntry>,
    pub items: Vec<ItemEntry>,
    pub drop_overrides: Vec<DropEntry>,
    pub crafting_recipes: Vec<RecipeEntry>,
    pub audio: HashMap<String, Vec<String>>,
    pub player_speed: f32,
    pub sun_illuminance: f32,
    pub ambient_brightness: f32,
}

impl WorldManifest {
    pub fn schema_version() -> u32 {
        1
    }

    /// Write manifest to `{world_dir}/world.json`. Creates dirs if needed.
    pub fn write(&self, world_dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(world_dir)?;
        let path = world_dir.join("world.json");
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, json)
    }

    /// Read manifest from `{world_dir}/world.json`.
    pub fn read(world_dir: &Path) -> std::io::Result<Self> {
        let path = world_dir.join("world.json");
        let json = std::fs::read_to_string(path)?;
        serde_json::from_str(&json).map_err(std::io::Error::other)
    }
}

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Plugin that writes `world.json` into the world data directory on startup.
///
/// The file is only written if it does not already exist, so existing worlds
/// are never overwritten. Generic over the voxel type `V` and item type `I`
/// so the manifest can enumerate their full palettes.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::world::manifest::WorldManifestPlugin;
/// use voxel_framework::voxel::DefaultVoxel;
/// use voxel_framework::items::DefaultItem;
///
/// App::new()
///     .add_plugins(WorldManifestPlugin::<DefaultVoxel, DefaultItem>::new("DefaultVoxel"));
/// ```
pub struct WorldManifestPlugin<V: VoxelType, I: ItemType> {
    pub voxel_type_name: &'static str,
    _v: PhantomData<V>,
    _i: PhantomData<I>,
}

impl<V: VoxelType, I: ItemType> WorldManifestPlugin<V, I> {
    pub fn new(voxel_type_name: &'static str) -> Self {
        Self {
            voxel_type_name,
            _v: PhantomData,
            _i: PhantomData,
        }
    }
}

impl<V: VoxelType, I: ItemType> Plugin for WorldManifestPlugin<V, I> {
    fn build(&self, app: &mut App) {
        let voxel_type_name = self.voxel_type_name;
        // PostStartup: after the game's own Startup systems have filled the
        // block and item registries the palette is read from.
        app.add_systems(
            PostStartup,
            move |world_config: Res<WorldConfig>,
                  world_data_dir: Res<WorldDataDir>,
                  blocks: Option<Res<BlockRegistry<V>>>,
                  items: Option<Res<ItemRegistry<I>>>,
                  block_drops: Option<Res<BlockDropRegistry<I>>>,
                  crafting_registry: Option<Res<CraftingRegistry<I>>>,
                  sfx_config: Option<Res<SfxConfig>>,
                  player_config: Option<Res<PlayerConfig>>| {
                write_manifest_system::<V, I>(
                    voxel_type_name,
                    &world_config,
                    &world_data_dir,
                    blocks.as_deref(),
                    items.as_deref(),
                    block_drops.as_deref(),
                    crafting_registry.as_deref(),
                    sfx_config.as_deref(),
                    player_config.as_deref(),
                );
            },
        );
    }
}

// ─── Startup system ───────────────────────────────────────────────────────────

fn write_manifest_system<V: VoxelType, I: ItemType>(
    voxel_type_name: &'static str,
    world_config: &WorldConfig,
    world_data_dir: &WorldDataDir,
    blocks: Option<&BlockRegistry<V>>,
    items_registry: Option<&ItemRegistry<I>>,
    block_drops: Option<&BlockDropRegistry<I>>,
    crafting_registry: Option<&CraftingRegistry<I>>,
    sfx_config: Option<&SfxConfig>,
    player_config: Option<&PlayerConfig>,
) {
    let world_dir = std::path::Path::new(world_data_dir.as_str());
    let manifest_path = world_dir.join("world.json");

    // Skip if already exists.
    if manifest_path.exists() {
        return;
    }

    // ── Voxel palette ─────────────────────────────────────────────────────────
    // Air at byte 0, then all non-air entries for bytes 1..=255.
    let mut voxel_palette: Vec<VoxelPaletteEntry> = {
        let mut out = Vec::new();
        let air = V::air();
        // Always include air at byte 0.
        out.push(VoxelPaletteEntry {
            byte: 0,
            name: air.name().to_string(),
            color: air.color(),
            hardness: blocks.map_or(DEFAULT_HARDNESS, |b| b.hardness_of(air)),
            mining_level: blocks.map_or(DEFAULT_MINING_LEVEL, |b| b.mining_level_of(air)),
            alpha: air.alpha(),
            is_solid: air.is_solid(),
        });
        for b in 1u8..=255 {
            let v = V::from_byte(b);
            if v == air {
                continue; // unknown byte — maps to air, skip
            }
            out.push(VoxelPaletteEntry {
                byte: b,
                name: v.name().to_string(),
                color: v.color(),
                hardness: blocks.map_or(DEFAULT_HARDNESS, |b| b.hardness_of(v)),
                mining_level: blocks.map_or(DEFAULT_MINING_LEVEL, |b| b.mining_level_of(v)),
                alpha: v.alpha(),
                is_solid: v.is_solid(),
            });
        }
        out
    };
    // Deduplicate by byte (shouldn't be needed but defensive).
    voxel_palette.dedup_by_key(|e| e.byte);

    // ── Item palette ──────────────────────────────────────────────────────────
    let items: Vec<ItemEntry> = {
        let empty = I::default();
        let mut out = Vec::new();
        for b in 0u8..=255 {
            let item = I::from_byte(b);
            // Skip non-empty sentinels that map back to empty (unknown bytes).
            if item == empty && b != 0 {
                continue;
            }
            out.push(ItemEntry {
                byte: b,
                name: item.name().to_string(),
                color: item.color(),
                tool_level: items_registry.map_or(0, |r| r.tool_of(item).0),
                tool_speed: items_registry.map_or(1.0, |r| r.tool_of(item).1),
            });
        }
        out
    };

    // ── Drop overrides ────────────────────────────────────────────────────────
    // One entry per drop of a registered block, by voxel byte, then in
    // registration order. Drops of an unregistered block id are skipped.
    let mut drop_overrides: Vec<DropEntry> = match (block_drops, blocks) {
        (Some(drops), Some(blocks)) => drops
            .iter()
            .filter_map(|(block_id, defs)| {
                blocks
                    .get(block_id.as_str())
                    .map(|block| (block.voxel().to_byte(), defs))
            })
            .flat_map(|(voxel_byte, defs)| {
                defs.iter().map(move |drop| DropEntry {
                    voxel_byte,
                    item_byte: drop.item().to_byte(),
                    min_count: drop.count().min,
                    max_count: drop.count().max,
                    chance: drop.chance(),
                })
            })
            .collect(),
        _ => Vec::new(),
    };
    drop_overrides.sort_by_key(|entry| entry.voxel_byte);

    // ── Crafting recipes ──────────────────────────────────────────────────────
    let crafting_recipes: Vec<RecipeEntry> = match crafting_registry {
        Some(registry) => registry
            .recipes
            .iter()
            .map(|r| RecipeEntry {
                name: r.name.to_string(),
                inputs: r
                    .ingredients
                    .iter()
                    .map(|ing| (ing.item.to_byte(), ing.count))
                    .collect(),
                outputs: r
                    .outputs
                    .iter()
                    .map(|out| (out.item.to_byte(), out.count))
                    .collect(),
            })
            .collect(),
        None => Vec::new(),
    };

    // ── Audio ─────────────────────────────────────────────────────────────────
    let audio: HashMap<String, Vec<String>> = match sfx_config {
        Some(cfg) => cfg.sounds.clone(),
        None => HashMap::new(),
    };

    // ── Player speed ──────────────────────────────────────────────────────────
    let player_speed = player_config.map(|c| c.speed).unwrap_or(4.0);

    // ── Assemble manifest ─────────────────────────────────────────────────────
    let manifest = WorldManifest {
        schema_version: WorldManifest::schema_version(),
        world_name: world_config.world_name.clone(),
        seed: world_config.seed,
        spawn_position: world_config.spawn_position,
        load_distance: world_config.load_distance,
        unload_distance: world_config.unload_distance,
        voxel_type: voxel_type_name.to_string(),
        voxel_palette,
        items,
        drop_overrides,
        crafting_recipes,
        audio,
        player_speed,
        sun_illuminance: world_config.lighting.sun_illuminance,
        ambient_brightness: world_config.lighting.ambient_brightness,
    };

    match manifest.write(world_dir) {
        Ok(()) => eprintln!(
            "voxel-framework: world manifest written to {:?}",
            manifest_path
        ),
        Err(e) => eprintln!(
            "voxel-framework: failed to write world manifest to {:?}: {e}",
            manifest_path
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::inventory::DefaultItem;
    use crate::voxel::DefaultVoxel;

    fn write_default_manifest(dir: &Path) {
        write_manifest_system::<DefaultVoxel, DefaultItem>(
            "DefaultVoxel",
            &WorldConfig::default(),
            &WorldDataDir(dir.to_string_lossy().into_owned()),
            None,
            None,
            None,
            None,
            None,
            None,
        );
    }

    #[test]
    fn drop_overrides_come_from_the_block_drop_registry() {
        use crate::content::{BlockDefinition, BlockDropDefinition, DropCount};
        let dir = tempfile::tempdir().unwrap();
        let mut blocks = BlockRegistry::<DefaultVoxel>::default();
        blocks
            .register(BlockDefinition::new("rock", DefaultVoxel::Rock))
            .unwrap();
        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        drops.register_drop(
            "rock",
            BlockDropDefinition::new(DefaultItem::RockFragment, DropCount::range(1, 3))
                .with_chance(0.5),
        );
        drops.register_drop(
            "not_a_block",
            BlockDropDefinition::fixed(DefaultItem::Coal, 1),
        );
        write_manifest_system::<DefaultVoxel, DefaultItem>(
            "DefaultVoxel",
            &WorldConfig::default(),
            &WorldDataDir(dir.path().to_string_lossy().into_owned()),
            Some(&blocks),
            None,
            Some(&drops),
            None,
            None,
            None,
        );
        let manifest = WorldManifest::read(dir.path()).unwrap();
        assert_eq!(manifest.drop_overrides.len(), 1);
        let entry = &manifest.drop_overrides[0];
        assert_eq!(
            (
                entry.voxel_byte,
                entry.item_byte,
                entry.min_count,
                entry.max_count,
                entry.chance
            ),
            (
                DefaultVoxel::Rock.to_byte(),
                DefaultItem::RockFragment.to_byte(),
                1,
                3,
                0.5
            )
        );
    }

    #[test]
    fn palette_mining_data_comes_from_the_registries() {
        let dir = tempfile::tempdir().unwrap();
        let mut blocks = BlockRegistry::<DefaultVoxel>::default();
        for definition in DefaultVoxel::block_definitions() {
            blocks.insert_or_replace(definition);
        }
        let mut items = ItemRegistry::<DefaultItem>::default();
        for definition in DefaultItem::item_definitions() {
            items.insert_or_replace(definition);
        }
        write_manifest_system::<DefaultVoxel, DefaultItem>(
            "DefaultVoxel",
            &WorldConfig::default(),
            &WorldDataDir(dir.path().to_string_lossy().into_owned()),
            Some(&blocks),
            Some(&items),
            None,
            None,
            None,
            None,
        );
        let manifest = WorldManifest::read(dir.path()).unwrap();
        let rock = manifest
            .voxel_palette
            .iter()
            .find(|e| e.byte == DefaultVoxel::Rock.to_byte())
            .unwrap();
        assert_eq!((rock.hardness, rock.mining_level), (3.0, 1));
        let pickaxe = manifest
            .items
            .iter()
            .find(|e| e.byte == DefaultItem::IronPickaxe.to_byte())
            .unwrap();
        assert_eq!((pickaxe.tool_level, pickaxe.tool_speed), (2, 4.0));
    }

    #[test]
    fn startup_writes_manifest_that_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        write_default_manifest(dir.path());

        let manifest = WorldManifest::read(dir.path()).expect("manifest should be written");
        let config = WorldConfig::default();
        assert_eq!(manifest.schema_version, WorldManifest::schema_version());
        assert_eq!(manifest.voxel_type, "DefaultVoxel");
        assert_eq!(manifest.seed, config.seed);
        assert_eq!(manifest.world_name, config.world_name);
        // Air at byte 0, then the four DefaultVoxel materials; unknown bytes skipped.
        let bytes: Vec<u8> = manifest.voxel_palette.iter().map(|e| e.byte).collect();
        assert_eq!(bytes, vec![0, 1, 2, 3, 4]);
        assert!(!manifest.voxel_palette[0].is_solid);
        assert!(manifest.drop_overrides.is_empty());
        assert!(manifest.crafting_recipes.is_empty());
    }

    #[test]
    fn startup_never_overwrites_existing_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world.json");
        std::fs::write(&path, "{\"keep\": true}").unwrap();

        write_default_manifest(dir.path());

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"keep\": true}");
    }

    #[test]
    fn read_missing_manifest_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let err = WorldManifest::read(dir.path()).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    }

    #[test]
    fn read_corrupt_manifest_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{ not json").unwrap();
        assert!(WorldManifest::read(dir.path()).is_err());
    }

    #[test]
    fn write_creates_missing_world_dir() {
        let dir = tempfile::tempdir().unwrap();
        let world_dir = dir.path().join("worlds").join("new");
        write_default_manifest(&dir.path().join("seed"));
        let manifest = WorldManifest::read(&dir.path().join("seed")).unwrap();

        manifest.write(&world_dir).unwrap();

        assert!(world_dir.join("world.json").is_file());
    }
}
