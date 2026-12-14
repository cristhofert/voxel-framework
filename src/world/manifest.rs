//! World manifest — the saved identity of a world.
//!
//! [`WorldManifestPlugin`] writes `{world_dir}/world.json` on the first start
//! of a world, and [`WorldConfig::from_storage`] reads it back when the
//! world is reopened.
//!
//! # The contract
//!
//! `world.json` is a read contract, not a debug dump. It holds exactly what
//! is needed to reopen a world with the configuration it was created with:
//!
//! | Key | Source |
//! |---|---|
//! | `schema_version` | [`WorldManifest::schema_version`] (currently `2`) |
//! | `world_name` | [`WorldConfig::world_name`] |
//! | `seed` | [`WorldConfig::seed`] |
//! | `spawn_position` | [`WorldConfig::spawn_position`] |
//! | `load_distance` | [`WorldConfig::load_distance`] |
//! | `unload_distance` | [`WorldConfig::unload_distance`] |
//!
//! Game data (the voxel palette, items, drops, recipes) is not saved here:
//! it lives in the registries, which the game fills at startup.
//!
//! A version-1 file, written before 0.15, still reads: its extra fields are
//! ignored. So does an `asteroids` field written by an earlier 0.15
//! development build: generator settings are not part of the manifest, a
//! generator reads its own (the asteroid generator its `[asteroids]` section
//! through `AsteroidConfigToml`).

use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::world::config::WorldConfig;
use crate::world::storage::WorldStorage;

// ─── WorldManifest ────────────────────────────────────────────────────────────

/// Contents of `world.json`: the saved [`WorldConfig`] of a world.
///
/// Build it with [`WorldManifest::from_config`] and turn it back with
/// [`WorldManifest::into_config`]. See the [module docs](self) for the
/// contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldManifest {
    /// Version of the file layout. [`WorldManifest::schema_version`] when
    /// written by this version.
    pub schema_version: u32,
    /// [`WorldConfig::world_name`].
    pub world_name: String,
    /// [`WorldConfig::seed`].
    pub seed: u64,
    /// [`WorldConfig::spawn_position`].
    pub spawn_position: [f32; 3],
    /// [`WorldConfig::load_distance`].
    pub load_distance: f32,
    /// [`WorldConfig::unload_distance`].
    pub unload_distance: f32,
}

impl WorldManifest {
    /// The schema version this crate writes: `2`.
    pub fn schema_version() -> u32 {
        2
    }

    /// The manifest of `config`, with the current schema version.
    pub fn from_config(config: &WorldConfig) -> Self {
        Self {
            schema_version: Self::schema_version(),
            world_name: config.world_name.clone(),
            seed: config.seed,
            spawn_position: config.spawn_position,
            load_distance: config.load_distance,
            unload_distance: config.unload_distance,
        }
    }

    /// The [`WorldConfig`] this manifest was written from.
    pub fn into_config(self) -> WorldConfig {
        WorldConfig {
            world_name: self.world_name,
            seed: self.seed,
            spawn_position: self.spawn_position,
            load_distance: self.load_distance,
            unload_distance: self.unload_distance,
        }
    }

    /// Write manifest to `{world_dir}/world.json`. Creates dirs if needed.
    ///
    /// The file is replaced atomically: a failed or interrupted write keeps
    /// the previous manifest.
    pub fn write(&self, world_dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(world_dir)?;
        let path = world_dir.join("world.json");
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        crate::atomic_write::atomic_write(&path, &json)
    }

    /// Read manifest from `{world_dir}/world.json`.
    pub fn read(world_dir: &Path) -> std::io::Result<Self> {
        let path = world_dir.join("world.json");
        let json = std::fs::read_to_string(path)?;
        serde_json::from_str(&json).map_err(std::io::Error::other)
    }
}

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Plugin that writes `world.json` into the world directory on startup.
///
/// The directory is [`WorldStorage::world_dir`]; the plugin initializes the
/// default [`WorldStorage`] when the game inserted none, and writes nothing
/// when the storage is disabled. The file is written from [`WorldConfig`] in `PostStartup`, after
/// `world.toml` and any saved settings were loaded, and only if it does not
/// already exist, so existing worlds are never overwritten.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::world::manifest::WorldManifestPlugin;
///
/// App::new().add_plugins(WorldManifestPlugin);
/// ```
pub struct WorldManifestPlugin;

impl Plugin for WorldManifestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldStorage>();
        app.add_systems(
            PostStartup,
            |world_config: Res<WorldConfig>, storage: Res<WorldStorage>| {
                let Some(world_dir) = storage.world_dir() else {
                    return;
                };
                write_manifest_system(&world_config, &world_dir);
            },
        );
    }
}

// ─── Startup system ───────────────────────────────────────────────────────────

fn write_manifest_system(world_config: &WorldConfig, world_dir: &Path) {
    let manifest_path = world_dir.join("world.json");

    // Skip if already exists.
    if manifest_path.exists() {
        return;
    }

    match WorldManifest::from_config(world_config).write(world_dir) {
        Ok(()) => tracing::info!("world manifest written to {:?}", manifest_path),
        Err(e) => tracing::error!("failed to write world manifest to {:?}: {e}", manifest_path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_default_manifest(dir: &Path) {
        write_manifest_system(&WorldConfig::default(), dir);
    }

    #[test]
    fn startup_writes_manifest_that_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        write_default_manifest(dir.path());

        let manifest = WorldManifest::read(dir.path()).expect("manifest should be written");
        let config = WorldConfig::default();
        assert_eq!(manifest.schema_version, WorldManifest::schema_version());
        assert_eq!(manifest.seed, config.seed);
        assert_eq!(manifest.world_name, config.world_name);
    }

    fn custom_config() -> WorldConfig {
        WorldConfig {
            world_name: "custom".to_string(),
            seed: 1234,
            spawn_position: [1.0, 2.0, 3.0],
            load_distance: 96.0,
            unload_distance: 128.0,
        }
    }

    #[test]
    fn manifest_round_trip_restores_the_whole_config() {
        let dir = tempfile::tempdir().unwrap();
        let config = custom_config();
        WorldManifest::from_config(&config)
            .write(dir.path())
            .unwrap();

        let restored = WorldManifest::read(dir.path()).unwrap().into_config();

        assert_eq!(restored.world_name, config.world_name);
        assert_eq!(restored.seed, config.seed);
        assert_eq!(restored.spawn_position, config.spawn_position);
        assert_eq!(restored.load_distance, config.load_distance);
        assert_eq!(restored.unload_distance, config.unload_distance);
    }

    #[test]
    fn manifest_holds_only_the_contract_fields() {
        let dir = tempfile::tempdir().unwrap();
        write_default_manifest(dir.path());

        let text = std::fs::read_to_string(dir.path().join("world.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();

        assert_eq!(
            keys,
            vec![
                "load_distance",
                "schema_version",
                "seed",
                "spawn_position",
                "unload_distance",
                "world_name",
            ]
        );
        assert_eq!(value["schema_version"], 2);
    }

    #[test]
    fn a_version_one_manifest_still_reads() {
        let dir = tempfile::tempdir().unwrap();
        let v1 = r#"{
  "schema_version": 1,
  "world_name": "old",
  "seed": 7,
  "spawn_position": [0.0, 10.0, 0.0],
  "load_distance": 150.0,
  "unload_distance": 200.0,
  "voxel_type": "DefaultVoxel",
  "voxel_palette": [{"byte": 0, "name": "Air", "color": [0.0, 0.0, 0.0, 0.0],
    "hardness": 0.0, "mining_level": 0, "alpha": 0.0, "is_solid": false}],
  "items": [],
  "drop_overrides": [],
  "crafting_recipes": [],
  "audio": {},
  "player_speed": 4.0,
  "sun_illuminance": 15000.0,
  "ambient_brightness": 0.1
}"#;
        std::fs::write(dir.path().join("world.json"), v1).unwrap();

        let config = WorldManifest::read(dir.path())
            .expect("a version-1 manifest must read")
            .into_config();

        assert_eq!(config.world_name, "old");
        assert_eq!(config.seed, 7);
        assert_eq!(config.spawn_position, [0.0, 10.0, 0.0]);
    }

    #[test]
    fn an_asteroids_field_of_an_earlier_development_build_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let json = r#"{
  "schema_version": 2,
  "world_name": "dev",
  "seed": 3,
  "spawn_position": [0.0, 0.0, 0.0],
  "load_distance": 150.0,
  "unload_distance": 200.0,
  "asteroids": {"seed": 9, "count": 3, "min_radius": 40.0, "max_radius": 100.0}
}"#;
        std::fs::write(dir.path().join("world.json"), json).unwrap();

        let config = WorldManifest::read(dir.path())
            .expect("an extra asteroids field must not fail reading")
            .into_config();

        assert_eq!(config.world_name, "dev");
        assert_eq!(config.seed, 3);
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
