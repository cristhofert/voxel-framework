//! Spawn-point persistence for the player.
//!
//! Saves and loads the player's spawn position to/from a JSON file
//! (`player_data.json`) inside the world directory
//! ([`WorldStorage::world_dir`](crate::world::WorldStorage::world_dir)).  The format is
//! intentionally simple and hand-editable:
//!
//! ```json
//! {"spawn_x": 8.0, "spawn_y": 60.0, "spawn_z": 8.0}
//! ```
//!
//! # Contract
//!
//! * [`save_spawn_position`] creates or overwrites `{data_dir}/player_data.json`.
//! * [`load_spawn_position`] returns `None` if the file is missing or
//!   unparseable — callers should fall back to their configured default.
//! * [`save_spawn_position`] replaces the file atomically (a temporary file
//!   renamed over it) and returns the error of a failed write; neither
//!   function panics.

use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

// ─── On-disk format ──────────────────────────────────────────────────────────

/// JSON representation of the player's persistent spawn point.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) struct PlayerSaveData {
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub spawn_z: f32,
}

// ─── Public API ───────────────────────────────────────────────────────────────

/// Saves the spawn position to `{data_dir}/player_data.json`.
///
/// Creates the directory and file if they do not exist; replaces the file if
/// it does. The new content is written to a temporary file next to it and
/// renamed over it, so a failed or interrupted write keeps the previous file.
///
/// # Errors
///
/// Returns the I/O error if the directory cannot be created or the file
/// cannot be written.
///
/// # Examples
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::player::persistence::save_spawn_position;
///
/// save_spawn_position(Vec3::new(8.0, 60.0, 8.0), "./worlds/survival")
///     .expect("cannot save the spawn point");
/// ```
pub fn save_spawn_position(pos: Vec3, data_dir: impl AsRef<Path>) -> std::io::Result<()> {
    let data_dir = data_dir.as_ref();
    let data = PlayerSaveData {
        spawn_x: pos.x,
        spawn_y: pos.y,
        spawn_z: pos.z,
    };
    let path = data_dir.join("player_data.json");
    std::fs::create_dir_all(data_dir)?;
    let json = serde_json::to_vec(&data).map_err(std::io::Error::other)?;
    crate::atomic_write::atomic_write(&path, &json)
}

/// Loads the spawn position from `{data_dir}/player_data.json`.
///
/// Returns `None` if the file does not exist or cannot be parsed.  The caller
/// should fall back to [`crate::player::PlayerConfig::spawn_position`] in that
/// case.
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::player::persistence::load_spawn_position;
///
/// if let Some(pos) = load_spawn_position("./worlds/survival") {
///     println!("Loaded spawn: {:?}", pos);
/// }
/// ```
pub fn load_spawn_position(data_dir: impl AsRef<Path>) -> Option<Vec3> {
    let path = data_dir.as_ref().join("player_data.json");
    let json = std::fs::read_to_string(&path).ok()?;
    let data: PlayerSaveData = match serde_json::from_str(&json) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!("failed to parse '{}': {}", path.display(), e);
            return None;
        }
    };
    Some(Vec3::new(data.spawn_x, data.spawn_y, data.spawn_z))
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_serialise() {
        let pos = Vec3::new(1.5, 64.0, -3.25);
        let data = PlayerSaveData {
            spawn_x: pos.x,
            spawn_y: pos.y,
            spawn_z: pos.z,
        };
        let json = serde_json::to_string(&data).unwrap();
        let loaded: PlayerSaveData = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.spawn_x, pos.x);
        assert_eq!(loaded.spawn_y, pos.y);
        assert_eq!(loaded.spawn_z, pos.z);
    }

    #[test]
    fn save_then_load_returns_the_same_position() {
        let temp = tempfile::tempdir().unwrap();
        let data_dir = temp.path();
        let pos = Vec3::new(-12.5, 70.25, 3.0);

        save_spawn_position(pos, data_dir).unwrap();

        assert_eq!(load_spawn_position(data_dir), Some(pos));
    }

    #[test]
    fn save_creates_missing_data_directories() {
        let temp = tempfile::tempdir().unwrap();
        let data_dir = temp.path().join("worlds").join("survival");

        save_spawn_position(Vec3::ONE, &data_dir).unwrap();

        assert!(data_dir.join("player_data.json").is_file());
        assert_eq!(load_spawn_position(&data_dir), Some(Vec3::ONE));
    }

    #[test]
    fn save_overwrites_a_previous_spawn() {
        let temp = tempfile::tempdir().unwrap();
        let data_dir = temp.path();

        save_spawn_position(Vec3::new(1.0, 2.0, 3.0), data_dir).unwrap();
        save_spawn_position(Vec3::new(4.0, 5.0, 6.0), data_dir).unwrap();

        assert_eq!(
            load_spawn_position(data_dir),
            Some(Vec3::new(4.0, 5.0, 6.0))
        );
    }

    #[test]
    fn load_without_a_file_returns_none() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(load_spawn_position(temp.path()), None);
    }

    #[test]
    fn load_corrupt_or_incomplete_json_returns_none_instead_of_panicking() {
        let temp = tempfile::tempdir().unwrap();
        let data_dir = temp.path();
        let path = temp.path().join("player_data.json");

        for contents in ["not json", "", r#"{"spawn_x": 1.0, "spawn_y": 2.0}"#] {
            std::fs::write(&path, contents).unwrap();
            assert_eq!(
                load_spawn_position(data_dir),
                None,
                "contents: {contents:?}"
            );
        }
    }

    #[test]
    fn load_reads_the_documented_hand_editable_format() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(
            temp.path().join("player_data.json"),
            r#"{"spawn_x": 8.0, "spawn_y": 60.0, "spawn_z": 8.0}"#,
        )
        .unwrap();

        assert_eq!(
            load_spawn_position(temp.path()),
            Some(Vec3::new(8.0, 60.0, 8.0))
        );
    }

    #[test]
    fn save_into_an_unwritable_location_returns_the_error() {
        // `data_dir` is an existing *file*, so the directory cannot be
        // created. The error is returned to the caller, never a panic.
        let temp = tempfile::tempdir().unwrap();
        let blocker = temp.path().join("not_a_dir");
        std::fs::write(&blocker, "x").unwrap();

        assert!(save_spawn_position(Vec3::ONE, &blocker).is_err());

        assert_eq!(load_spawn_position(&blocker), None);
    }
}
