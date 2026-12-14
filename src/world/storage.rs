//! Where the files of a world are stored.
//!
//! [`WorldStorage`] is the one place a game chooses the directory of its
//! world, or runs without storing anything. Every plugin that reads or writes
//! world files reads it when it uses a path:
//!
//! | Plugin | File |
//! |---|---|
//! | [`PersistencePlugin`](crate::world::PersistencePlugin) | `{root}/{world}/chunks/chunk_X_Y_Z.bin` |
//! | [`PlayerPlugin`](crate::player::PlayerPlugin) | `{root}/{world}/player_data.json` |
//! | [`SettingsPlugin`](crate::settings::SettingsPlugin) | `{root}/{world}/settings.json` |
//! | `WorldManifestPlugin` (feature `crafting`) | `{root}/{world}/world.json` |

use std::path::{Path, PathBuf};

use bevy::prelude::*;

/// Root directory of [`WorldStorage::default`], relative to the working
/// directory.
pub const DEFAULT_STORAGE_ROOT: &str = "worlds";

/// World name of [`WorldStorage::default`].
pub const DEFAULT_WORLD_NAME: &str = "world";

/// Where the files of the active world are stored, or that none are.
///
/// A world is stored in `{root}/{world}/`. The default is `worlds/world/`,
/// relative to the working directory. Insert the resource once, while
/// building the app, before or after the plugins:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
///     .add_plugins(PersistencePlugin::<DefaultVoxel>::new())
///     .insert_resource(WorldStorage::new("/home/me/.local/share/my_game", "survival"));
/// ```
///
/// With [`WorldStorage::disabled`] the plugins of the framework read and
/// write no world file: chunks are generated and never restored or saved,
/// the player spawns at
/// [`PlayerConfig::spawn_position`](crate::player::PlayerConfig::spawn_position),
/// settings keep their configured values and no manifest is written. Tests
/// and tools use it, or point the storage at a temporary directory.
///
/// The plugins that use it initialize the default when the game inserted
/// none, and never overwrite one. They read it at startup, so a value
/// inserted later, by a game system, is not seen by the startup loads.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct WorldStorage {
    location: Option<Location>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Location {
    root: PathBuf,
    world: String,
}

impl Default for WorldStorage {
    fn default() -> Self {
        Self::new(DEFAULT_STORAGE_ROOT, DEFAULT_WORLD_NAME)
    }
}

impl WorldStorage {
    /// The world `world` stored in `{root}/{world}/`.
    pub fn new(root: impl Into<PathBuf>, world: impl Into<String>) -> Self {
        Self {
            location: Some(Location {
                root: root.into(),
                world: world.into(),
            }),
        }
    }

    /// No storage: no world file is read or written.
    pub fn disabled() -> Self {
        Self { location: None }
    }

    /// `true` unless the storage is [`disabled`](Self::disabled).
    pub fn is_enabled(&self) -> bool {
        self.location.is_some()
    }

    /// The root directory that holds the worlds.
    pub fn root(&self) -> Option<&Path> {
        self.location.as_ref().map(|l| l.root.as_path())
    }

    /// The name of the world, which is its directory under the root.
    pub fn world(&self) -> Option<&str> {
        self.location.as_ref().map(|l| l.world.as_str())
    }

    /// The directory of the world: `{root}/{world}`.
    pub fn world_dir(&self) -> Option<PathBuf> {
        self.location.as_ref().map(|l| l.root.join(&l.world))
    }

    /// The directory of the saved chunks: `{root}/{world}/chunks`.
    pub fn chunks_dir(&self) -> Option<PathBuf> {
        self.world_dir().map(|dir| dir.join("chunks"))
    }

    /// The settings file: `{root}/{world}/settings.json`.
    pub fn settings_file(&self) -> Option<PathBuf> {
        self.world_dir().map(|dir| dir.join("settings.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_the_world_named_world_under_worlds() {
        let storage = WorldStorage::default();
        assert!(storage.is_enabled());
        assert_eq!(storage.root(), Some(Path::new("worlds")));
        assert_eq!(storage.world(), Some("world"));
        assert_eq!(storage.world_dir(), Some(PathBuf::from("worlds/world")));
    }

    #[test]
    fn every_path_is_under_the_chosen_root() {
        let storage = WorldStorage::new("/data/saves", "alpha");
        assert_eq!(
            storage.world_dir(),
            Some(PathBuf::from("/data/saves/alpha"))
        );
        assert_eq!(
            storage.chunks_dir(),
            Some(PathBuf::from("/data/saves/alpha/chunks"))
        );
        assert_eq!(
            storage.settings_file(),
            Some(PathBuf::from("/data/saves/alpha/settings.json"))
        );
    }

    #[test]
    fn a_disabled_storage_has_no_path() {
        let storage = WorldStorage::disabled();
        assert!(!storage.is_enabled());
        assert_eq!(storage.root(), None);
        assert_eq!(storage.world(), None);
        assert_eq!(storage.world_dir(), None);
        assert_eq!(storage.chunks_dir(), None);
        assert_eq!(storage.settings_file(), None);
    }
}
