//! Persistent user settings saved to the `settings.json` of a world
//! ([`WorldStorage::settings_file`]).
//!
//! [`PersistedSettings`] holds the four in-game slider values (FOV, SFX
//! volume, render distance, mouse sensitivity).
//!
//! [`SettingsPlugin`] does the whole job for one world: it applies the saved
//! file to the configuration resources at startup and writes the file when the
//! player leaves the Settings menu.
//!
//! # By hand
//!
//! A game with its own rules can read and write the file itself:
//!
//! ```rust,no_run
//! use voxel_framework::settings::PersistedSettings;
//! use voxel_framework::world::WorldStorage;
//!
//! let file = WorldStorage::new("worlds", "my_world").settings_file().unwrap();
//!
//! // Save
//! let settings = PersistedSettings {
//!     fov_degrees: 90.0,
//!     sfx_volume: 0.8,
//!     render_distance_chunks: 10,
//!     sensitivity_pct: 100,
//! };
//! settings.save_to(&file).expect("cannot save the settings");
//!
//! // Load
//! if let Some(saved) = PersistedSettings::load_from(&file) {
//!     println!("Loaded FOV: {}", saved.fov_degrees);
//! }
//! ```

mod custom;

use std::collections::BTreeMap;
use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::SfxConfig;
use crate::player::PlayerConfig;
use crate::world::{ChunkManager, WorldConfig, WorldStorage};

pub use custom::{
    CustomSettings, RegisterSettingExt, SettingChanged, SettingDef, SettingKind, SettingValue,
};

/// World units of load distance per render-distance step of the settings
/// menu. One step is one chunk.
pub const RENDER_DISTANCE_STEP: f32 = 16.0;

/// How far beyond the load distance chunks are kept when the render distance
/// comes from the settings menu or from a settings file.
pub const RENDER_DISTANCE_UNLOAD_MARGIN: f32 = 32.0;

/// Render distance in whole chunks for a load distance in world units: the
/// nearest whole chunk count, limited to `4`–`32`. The settings menu shows this
/// value and [`PersistedSettings::capture`] saves it, so both always agree.
pub(crate) fn render_distance_chunks(load_distance: f32) -> u32 {
    ((load_distance / RENDER_DISTANCE_STEP).round() as i64).clamp(4, 32) as u32
}

/// User-adjustable settings persisted to the settings file of a world
/// ([`WorldStorage::settings_file`]).
///
/// All four fields map directly to the in-game sliders exposed by
/// [`crate::ui::PauseMenuPlugin`]:
///
/// | Field | Slider | Range |
/// |-------|--------|-------|
/// | `fov_degrees` | Field of View | 50–120 |
/// | `sfx_volume` | SFX Volume | 0.0–1.0 |
/// | `render_distance_chunks` | Render Distance | 4–32 |
/// | `sensitivity_pct` | Mouse Sensitivity | 10–100 |
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedSettings {
    /// Vertical field-of-view in degrees. Valid range: `50.0`–`120.0`.
    pub fov_degrees: f32,
    /// SFX volume in the range `[0.0, 1.0]`.
    pub sfx_volume: f32,
    /// Render distance in chunks. Valid range: `4`–`32`. The menu steps by
    /// two chunks, but any value in the range is valid.
    pub render_distance_chunks: u32,
    /// Mouse sensitivity as a percentage of the default.
    /// `100` = default ("Minecraft-like" feel), `10` = slowest.
    /// The underlying [`crate::player::Player::sensitivity`] multiplier is
    /// `sensitivity_pct / 100`, combined internally with the hidden
    /// `MOUSE_SCALE` constant (rad/px) to produce camera rotation per mouse
    /// pixel.
    pub sensitivity_pct: u32,
}

impl PersistedSettings {
    /// Saves these settings to the file at `path`, usually
    /// [`WorldStorage::settings_file`].
    ///
    /// Creates the parent directory if it does not exist. The content is
    /// written to a temporary file next to `path` and renamed over it, so a
    /// failed or interrupted write keeps the previous file.
    ///
    /// # Errors
    ///
    /// Returns the I/O error if the directory or the file cannot be written.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        write_settings_file(path, &json)
    }

    /// Loads settings from the file at `path`.
    ///
    /// Returns `None` if the file does not exist or cannot be parsed (e.g. on
    /// the first run before any settings have been saved).
    pub fn load_from(path: &Path) -> Option<Self> {
        let data = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&data).ok()
    }

    /// Load distance in world units for the saved render distance, with the
    /// chunk count limited to the menu range `4`–`32`.
    pub fn load_distance(&self) -> f32 {
        self.render_distance_chunks.clamp(4, 32) as f32 * RENDER_DISTANCE_STEP
    }

    /// Reads the four settings from the resources the settings menu edits.
    ///
    /// A missing resource contributes the default of its type. The render
    /// distance is the load distance in whole chunks, limited to `4`–`32`.
    pub fn capture(
        player: Option<&PlayerConfig>,
        world: Option<&WorldConfig>,
        sfx: Option<&SfxConfig>,
    ) -> Self {
        let default_player = PlayerConfig::default();
        let player = player.unwrap_or(&default_player);
        let load_distance = world.map_or(WorldConfig::default().load_distance, |w| w.load_distance);
        let volume = sfx.map_or(SfxConfig::default().volume, |s| s.volume);
        Self {
            fov_degrees: player.fov_degrees,
            sfx_volume: volume,
            render_distance_chunks: render_distance_chunks(load_distance),
            sensitivity_pct: ((player.sensitivity * 100.0).round() as i64).clamp(10, 100) as u32,
        }
    }

    /// Writes these settings to the resources the settings menu edits.
    ///
    /// Every value is limited to the range documented on its field first; a
    /// field of view or volume that is not a finite number is skipped.
    ///
    /// The render distance is written to [`WorldConfig`] and [`ChunkManager`]
    /// only when it differs from the load distance already configured,
    /// compared in whole chunks as [`PersistedSettings::capture`] saves it:
    /// a configured 150 world units and a saved `9` are equal. The unload
    /// distance then becomes the load distance plus
    /// [`RENDER_DISTANCE_UNLOAD_MARGIN`]. A saved value equal to the
    /// configured one leaves both distances as they are, including a custom
    /// unload distance and a load distance that is not a whole number of
    /// chunks.
    pub fn apply(
        &self,
        player: Option<&mut PlayerConfig>,
        world: Option<&mut WorldConfig>,
        manager: Option<&mut ChunkManager>,
        sfx: Option<&mut SfxConfig>,
    ) {
        if let Some(player) = player {
            if self.fov_degrees.is_finite() {
                player.fov_degrees = self.fov_degrees.clamp(50.0, 120.0);
            }
            player.sensitivity = self.sensitivity_pct.clamp(10, 100) as f32 / 100.0;
        }
        if let Some(sfx) = sfx
            && self.sfx_volume.is_finite()
        {
            sfx.volume = self.sfx_volume.clamp(0.0, 1.0);
        }

        let load = self.load_distance();
        let unload = load + RENDER_DISTANCE_UNLOAD_MARGIN;
        let configured = match (&world, &manager) {
            (Some(world), _) => Some(world.load_distance),
            (None, Some(manager)) => Some(manager.load_distance),
            (None, None) => None,
        };
        // The file holds whole chunks, as `capture` saves them. A count equal
        // to the configured distance in whole chunks means the player did not
        // change it, so a distance that is not a whole number of chunks (150
        // units, saved as 9) is kept instead of becoming 144.
        let saved_chunks = self.render_distance_chunks.clamp(4, 32);
        if configured.is_some_and(|d| render_distance_chunks(d) == saved_chunks) {
            return;
        }
        if let Some(world) = world {
            world.load_distance = load;
            world.unload_distance = unload;
        }
        if let Some(manager) = manager {
            manager.load_distance = load;
            manager.unload_distance = unload;
        }
    }
}

/// Key of the settings file that holds the values of game-defined options.
const CUSTOM_KEY: &str = "custom";

/// Reads the values of game-defined options from a settings file.
///
/// Returns `None` when the file is missing or is not a JSON object. An entry
/// that is neither a boolean nor a number is skipped.
fn load_custom_values(path: &Path) -> Option<BTreeMap<String, SettingValue>> {
    let data = std::fs::read_to_string(path).ok()?;
    let root: serde_json::Value = serde_json::from_str(&data).ok()?;
    let root = root.as_object()?;
    let mut values = BTreeMap::new();
    if let Some(custom) = root.get(CUSTOM_KEY).and_then(|custom| custom.as_object()) {
        for (key, value) in custom {
            if let Ok(value) = serde_json::from_value::<SettingValue>(value.clone()) {
                values.insert(key.clone(), value);
            }
        }
    }
    Some(values)
}

/// Writes the built-in settings and the values of game-defined options to
/// one file. Without game-defined options the file is the same as the one
/// [`PersistedSettings::save_to`] writes.
fn save_with_custom(
    settings: &PersistedSettings,
    custom: Option<&BTreeMap<String, SettingValue>>,
    path: &Path,
) -> std::io::Result<()> {
    let Some(custom) = custom.filter(|custom| !custom.is_empty()) else {
        return settings.save_to(path);
    };
    let serde_json::Value::Object(mut root) =
        serde_json::to_value(settings).map_err(std::io::Error::other)?
    else {
        return Err(std::io::Error::other("settings are not a JSON object"));
    };
    let custom = serde_json::to_value(custom).map_err(std::io::Error::other)?;
    root.insert(CUSTOM_KEY.to_string(), custom);
    let json = serde_json::to_vec_pretty(&root).map_err(std::io::Error::other)?;
    write_settings_file(path, &json)
}

/// Creates the parent directory of `path` and replaces the file atomically.
fn write_settings_file(path: &Path, json: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    crate::atomic_write::atomic_write(path, json)
}

// ─── Messages ─────────────────────────────────────────────────────────────────

/// Asks for the current settings to be written to disk.
///
/// [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) writes it when the player
/// clicks Back in the Settings submenu. [`SettingsPlugin`] writes the current
/// settings (FOV, volume, render distance, sensitivity) to disk when it
/// arrives. Without that plugin the host game listens for this message and
/// persists them with [`PersistedSettings`].
#[derive(Message, Debug, Clone)]
pub struct SaveSettingsRequest;

// ─── SettingsPlugin ───────────────────────────────────────────────────────────

/// System sets of [`SettingsPlugin`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsSystems {
    /// `Startup`: the saved file is applied to the configuration resources.
    /// Runs after the `world.toml` load of `WorldConfigPlugin` and before
    /// [`spawn_player`](crate::player::spawn_player). Order your own startup
    /// systems after this set when they read the configured values.
    Load,
    /// `Update`: the file is written when a [`SaveSettingsRequest`] arrives.
    Save,
}

/// Loads and saves the settings of the pause menu for one world.
///
/// The settings menu of [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) edits
/// four values and writes [`SaveSettingsRequest`] when the player leaves it.
/// This plugin is the other half: it applies the saved file at startup and
/// writes the file on that request.
///
/// The file is [`WorldStorage::settings_file`]: `worlds/world/settings.json`
/// by default. The plugin initializes the default [`WorldStorage`] when the
/// game inserted none. With [`WorldStorage::disabled`] no file is read or
/// written: the configured values stay and a request writes nothing.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// # #[cfg(feature = "ui")]
/// # fn main() {
/// App::new()
///     .add_plugins(PauseMenuPlugin)
///     .add_plugins(SettingsPlugin)
///     .insert_resource(WorldStorage::new("worlds", "my_world"));
/// # }
/// # #[cfg(not(feature = "ui"))]
/// # fn main() {}
/// ```
///
/// # At startup
///
/// [`load_settings_system`] reads the file and writes its values to
/// [`PlayerConfig`], [`WorldConfig`], [`ChunkManager`] and [`SfxConfig`], each
/// only when the resource exists. See [`PersistedSettings::apply`] for the
/// limits and for how the unload distance is treated. A missing or unreadable
/// file leaves every configured value untouched.
///
/// # On `SaveSettingsRequest`
///
/// [`save_settings_system`] writes [`PersistedSettings::capture`] of the
/// current resources to the file. Any system may write the request; it does
/// not have to come from the pause menu.
///
/// # Game-defined options
///
/// Options added with
/// [`register_setting`](RegisterSettingExt::register_setting) are kept in the
/// same file, under the key `custom`. At startup their saved values are
/// written to [`CustomSettings`] and one [`SettingChanged`] is sent for each
/// value that changed; a value that is missing or cannot be used falls back
/// to the default of its option. The saved file lists every registered
/// option; a saved key that is no longer registered is dropped at the next
/// save.
///
/// The plugin is opt-in and no bundle adds it. It does not add the pause
/// menu, and it works without it.
#[derive(Debug, Clone, Copy, Default)]
pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldStorage>();
        // The pause menu registers it too; this plugin must run without it.
        app.add_message::<SaveSettingsRequest>();
        app.add_systems(
            Startup,
            load_settings_system
                .in_set(SettingsSystems::Load)
                .after(crate::world::config::load_world_config)
                .before(crate::player::spawn_player),
        );
        app.add_systems(Update, save_settings_system.in_set(SettingsSystems::Save));
    }
}

/// Applies the saved settings file to the configuration resources.
///
/// Added by [`SettingsPlugin`] in `Startup`, in [`SettingsSystems::Load`].
pub fn load_settings_system(
    storage: Res<WorldStorage>,
    mut player: Option<ResMut<PlayerConfig>>,
    mut world: Option<ResMut<WorldConfig>>,
    mut manager: Option<ResMut<ChunkManager>>,
    mut sfx: Option<ResMut<SfxConfig>>,
    custom: Option<ResMut<CustomSettings>>,
    changes: Option<ResMut<Messages<SettingChanged>>>,
) {
    let Some(file) = storage.settings_file() else {
        return;
    };
    if let Some(saved) = PersistedSettings::load_from(&file) {
        saved.apply(
            player.as_deref_mut(),
            world.as_deref_mut(),
            manager.as_deref_mut(),
            sfx.as_deref_mut(),
        );
    }

    // Game-defined options: a missing file leaves them as they are.
    let (Some(mut custom), Some(saved)) = (custom, load_custom_values(&file)) else {
        return;
    };
    let changed = custom.bypass_change_detection().apply_saved(&saved);
    if changed.is_empty() {
        return;
    }
    custom.set_changed();
    if let Some(mut changes) = changes {
        for key in changed {
            changes.write(SettingChanged { key });
        }
    }
}

/// Writes the settings file when a [`SaveSettingsRequest`] arrives.
///
/// Added by [`SettingsPlugin`] in `Update`, in [`SettingsSystems::Save`].
/// Several requests in one frame write the file once. A failed write is
/// logged with `warn!` and the previous file is kept.
pub fn save_settings_system(
    mut requests: MessageReader<SaveSettingsRequest>,
    storage: Res<WorldStorage>,
    player: Option<Res<PlayerConfig>>,
    world: Option<Res<WorldConfig>>,
    sfx: Option<Res<SfxConfig>>,
    custom: Option<Res<CustomSettings>>,
) {
    if requests.read().count() == 0 {
        return;
    }
    let Some(file) = storage.settings_file() else {
        return;
    };
    if let Err(error) = save_with_custom(
        &PersistedSettings::capture(player.as_deref(), world.as_deref(), sfx.as_deref()),
        custom.as_deref().map(CustomSettings::values),
        &file,
    ) {
        tracing::warn!(
            "failed to save the settings to '{}': {error}",
            file.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn saved() -> PersistedSettings {
        PersistedSettings {
            fov_degrees: 75.0,
            sfx_volume: 0.4,
            render_distance_chunks: 12,
            sensitivity_pct: 60,
        }
    }

    /// The settings file of the world `w` stored under `root`; its
    /// directory is created.
    fn file_in(root: &Path) -> PathBuf {
        let dir = root.join("w");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("settings.json")
    }

    /// App with the four resources at their defaults and the world `w`
    /// stored under `root`.
    fn settings_app(root: &Path) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<PlayerConfig>()
            .init_resource::<WorldConfig>()
            .init_resource::<ChunkManager>()
            .init_resource::<SfxConfig>()
            .add_plugins(SettingsPlugin)
            .insert_resource(WorldStorage::new(root, "w"));
        app
    }

    #[test]
    fn settings_are_saved_in_the_world_directory_of_the_storage() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = settings_app(dir.path());
        app.update();

        app.world_mut().write_message(SaveSettingsRequest);
        app.update();

        assert!(file_in(dir.path()).is_file());
    }

    #[test]
    fn without_storage_no_file_is_read_or_written() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<PlayerConfig>()
            .insert_resource(WorldStorage::disabled())
            .add_plugins(SettingsPlugin);
        app.world_mut().resource_mut::<PlayerConfig>().fov_degrees = 101.0;

        app.update();
        app.world_mut().write_message(SaveSettingsRequest);
        app.update();

        assert_eq!(app.world().resource::<PlayerConfig>().fov_degrees, 101.0);
        assert!(
            app.world()
                .resource::<WorldStorage>()
                .settings_file()
                .is_none()
        );
    }

    #[test]
    fn a_settings_file_that_cannot_be_written_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("not-a-dir");
        std::fs::write(&blocker, b"x").unwrap();

        let result = saved().save_to(&blocker.join("settings.json"));

        assert!(result.is_err());
    }

    #[test]
    fn a_saved_file_is_applied_at_startup() {
        let dir = tempfile::tempdir().unwrap();
        saved().save_to(&file_in(dir.path())).unwrap();
        let mut app = settings_app(dir.path());

        app.update();

        let player = app.world().resource::<PlayerConfig>();
        assert_eq!(player.fov_degrees, 75.0);
        assert!((player.sensitivity - 0.6).abs() < 1e-6);
        assert_eq!(app.world().resource::<SfxConfig>().volume, 0.4);
        let world = app.world().resource::<WorldConfig>();
        assert_eq!(world.load_distance, 192.0);
        assert_eq!(world.unload_distance, 224.0);
        let manager = app.world().resource::<ChunkManager>();
        assert_eq!(manager.load_distance, 192.0);
        assert_eq!(manager.unload_distance, 224.0);
    }

    #[test]
    fn a_missing_file_leaves_the_configuration_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = settings_app(dir.path());
        app.world_mut().resource_mut::<PlayerConfig>().fov_degrees = 101.0;

        app.update();

        assert_eq!(app.world().resource::<PlayerConfig>().fov_degrees, 101.0);
        let defaults = WorldConfig::default();
        let world = app.world().resource::<WorldConfig>();
        assert_eq!(world.load_distance, defaults.load_distance);
        assert_eq!(world.unload_distance, defaults.unload_distance);
    }

    #[test]
    fn an_unreadable_file_leaves_the_configuration_untouched() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(file_in(dir.path()), b"{ not json").unwrap();
        let mut app = settings_app(dir.path());

        app.update();

        assert_eq!(
            app.world().resource::<PlayerConfig>().fov_degrees,
            PlayerConfig::default().fov_degrees
        );
    }

    #[test]
    fn values_outside_the_menu_ranges_are_limited() {
        let mut player = PlayerConfig::default();
        let mut sfx = SfxConfig::default();
        let mut world = WorldConfig::default();
        PersistedSettings {
            fov_degrees: 500.0,
            sfx_volume: -3.0,
            render_distance_chunks: 1000,
            sensitivity_pct: 0,
        }
        .apply(Some(&mut player), Some(&mut world), None, Some(&mut sfx));

        assert_eq!(player.fov_degrees, 120.0);
        assert!((player.sensitivity - 0.1).abs() < 1e-6);
        assert_eq!(sfx.volume, 0.0);
        assert_eq!(world.load_distance, 32.0 * RENDER_DISTANCE_STEP);
    }

    #[test]
    fn values_that_are_not_numbers_are_skipped() {
        let mut player = PlayerConfig::default();
        let mut sfx = SfxConfig::default();
        PersistedSettings {
            fov_degrees: f32::NAN,
            sfx_volume: f32::INFINITY,
            ..saved()
        }
        .apply(Some(&mut player), None, None, Some(&mut sfx));

        assert_eq!(player.fov_degrees, PlayerConfig::default().fov_degrees);
        assert_eq!(sfx.volume, SfxConfig::default().volume);
    }

    #[test]
    fn a_render_distance_equal_to_the_configured_one_keeps_the_unload_distance() {
        let mut world = WorldConfig {
            load_distance: 192.0,
            unload_distance: 400.0,
            ..default()
        };
        let mut manager = ChunkManager::new(192.0, 400.0);

        saved().apply(None, Some(&mut world), Some(&mut manager), None);

        assert_eq!(world.unload_distance, 400.0);
        assert_eq!(manager.unload_distance, 400.0);
    }

    #[test]
    fn a_saved_count_equal_to_the_configured_one_rounded_keeps_both_distances() {
        // 150 units are 9.375 chunks; `capture` saves 9 for them.
        let mut world = WorldConfig {
            load_distance: 150.0,
            unload_distance: 200.0,
            ..default()
        };
        let mut manager = ChunkManager::new(150.0, 200.0);
        let file = PersistedSettings {
            render_distance_chunks: 9,
            ..saved()
        };

        file.apply(None, Some(&mut world), Some(&mut manager), None);

        assert_eq!((world.load_distance, world.unload_distance), (150.0, 200.0));
        assert_eq!(
            (manager.load_distance, manager.unload_distance),
            (150.0, 200.0)
        );
    }

    #[test]
    fn a_saved_count_different_from_the_configured_one_replaces_both_distances() {
        let mut world = WorldConfig {
            load_distance: 150.0,
            unload_distance: 200.0,
            ..default()
        };
        let mut manager = ChunkManager::new(150.0, 200.0);
        let file = PersistedSettings {
            render_distance_chunks: 10,
            ..saved()
        };

        file.apply(None, Some(&mut world), Some(&mut manager), None);

        assert_eq!((world.load_distance, world.unload_distance), (160.0, 192.0));
        assert_eq!(
            (manager.load_distance, manager.unload_distance),
            (160.0, 192.0)
        );
    }

    #[test]
    fn a_save_request_writes_the_current_values() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = settings_app(dir.path());
        app.update();
        assert!(!file_in(dir.path()).exists());

        {
            let world = app.world_mut();
            world.resource_mut::<PlayerConfig>().fov_degrees = 85.0;
            world.resource_mut::<PlayerConfig>().sensitivity = 0.35;
            world.resource_mut::<SfxConfig>().volume = 0.7;
            world.resource_mut::<WorldConfig>().load_distance = 20.0 * RENDER_DISTANCE_STEP;
            world.write_message(SaveSettingsRequest);
        }
        app.update();

        let written = PersistedSettings::load_from(&file_in(dir.path())).unwrap();
        assert_eq!(written.fov_degrees, 85.0);
        assert_eq!(written.sfx_volume, 0.7);
        assert_eq!(written.render_distance_chunks, 20);
        assert_eq!(written.sensitivity_pct, 35);
    }

    #[test]
    fn saving_unchanged_settings_keeps_the_configured_distances_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = settings_app(dir.path());
        first.update();
        first.world_mut().write_message(SaveSettingsRequest);
        first.update();
        let written = PersistedSettings::load_from(&file_in(dir.path())).unwrap();
        assert_eq!(
            written.render_distance_chunks, 9,
            "150 units are saved as 9 chunks"
        );

        let mut second = settings_app(dir.path());
        second.update();

        let world = second.world().resource::<WorldConfig>();
        assert_eq!((world.load_distance, world.unload_distance), (150.0, 200.0));
        let manager = second.world().resource::<ChunkManager>();
        let default = ChunkManager::default();
        assert_eq!(
            (manager.load_distance, manager.unload_distance),
            (default.load_distance, default.unload_distance)
        );
    }

    #[test]
    fn what_is_saved_is_what_the_next_start_loads() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = settings_app(dir.path());
        first.update();
        first.world_mut().resource_mut::<PlayerConfig>().fov_degrees = 65.0;
        first.world_mut().write_message(SaveSettingsRequest);
        first.update();

        let mut second = settings_app(dir.path());
        second.update();

        assert_eq!(second.world().resource::<PlayerConfig>().fov_degrees, 65.0);
    }

    #[test]
    fn the_plugin_runs_without_the_pause_menu_and_without_the_resources() {
        let dir = tempfile::tempdir().unwrap();
        saved().save_to(&file_in(dir.path())).unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(SettingsPlugin)
            .insert_resource(WorldStorage::new(dir.path(), "w"));

        app.update();
        app.world_mut().write_message(SaveSettingsRequest);
        app.update();
    }

    fn chamfer_and_scale(app: &mut App) {
        app.register_setting(SettingDef::toggle("chamfer", "Edge chamfer", true))
            .register_setting(SettingDef::stepper(
                "scale", "UI scale", 0.5, 2.0, 0.25, 1.0,
            ));
    }

    fn changed_keys(app: &mut App) -> Vec<String> {
        app.world_mut()
            .resource_mut::<Messages<SettingChanged>>()
            .drain()
            .map(|change| change.key)
            .collect()
    }

    #[test]
    fn game_defined_options_are_saved_with_the_built_in_ones() {
        let dir = tempfile::tempdir().unwrap();
        let path = file_in(dir.path());
        let mut app = settings_app(dir.path());
        chamfer_and_scale(&mut app);
        app.update();

        app.world_mut()
            .resource_mut::<CustomSettings>()
            .set("chamfer", SettingValue::Bool(false));
        app.world_mut().write_message(SaveSettingsRequest);
        app.update();

        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["custom"]["chamfer"], serde_json::json!(false));
        assert_eq!(json["custom"]["scale"], serde_json::json!(1.0));
        // The built-in part is still a file `PersistedSettings` reads.
        assert!(PersistedSettings::load_from(&path).is_some());
    }

    #[test]
    fn saved_game_defined_options_are_loaded_and_announced() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = settings_app(dir.path());
        chamfer_and_scale(&mut first);
        first.update();
        first
            .world_mut()
            .resource_mut::<CustomSettings>()
            .set("chamfer", SettingValue::Bool(false));
        first.world_mut().write_message(SaveSettingsRequest);
        first.update();

        let mut second = settings_app(dir.path());
        chamfer_and_scale(&mut second);
        second.world_mut().run_schedule(Startup);

        let custom = second.world().resource::<CustomSettings>();
        assert_eq!(custom.bool("chamfer"), Some(false));
        assert_eq!(custom.number("scale"), Some(1.0));
        assert_eq!(changed_keys(&mut second), ["chamfer"], "only what changed");
    }

    #[test]
    fn a_file_without_game_defined_options_leaves_them_at_their_defaults() {
        let dir = tempfile::tempdir().unwrap();
        saved().save_to(&file_in(dir.path())).unwrap();
        let mut app = settings_app(dir.path());
        chamfer_and_scale(&mut app);

        app.world_mut().run_schedule(Startup);

        assert_eq!(
            app.world().resource::<CustomSettings>().bool("chamfer"),
            Some(true)
        );
        assert!(changed_keys(&mut app).is_empty());
        assert_eq!(app.world().resource::<PlayerConfig>().fov_degrees, 75.0);
    }

    #[test]
    fn saved_values_that_cannot_be_used_fall_back_to_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            file_in(dir.path()),
            r#"{
                "fov_degrees": 75.0, "sfx_volume": 0.4,
                "render_distance_chunks": 12, "sensitivity_pct": 60,
                "custom": { "chamfer": "yes", "scale": 99.0, "gone": true }
            }"#,
        )
        .unwrap();
        let mut app = settings_app(dir.path());
        chamfer_and_scale(&mut app);

        app.world_mut().run_schedule(Startup);

        let custom = app.world().resource::<CustomSettings>();
        assert_eq!(custom.bool("chamfer"), Some(true), "not a boolean: default");
        assert_eq!(custom.number("scale"), Some(2.0), "out of range: limit");
        assert_eq!(custom.value("gone"), None, "not registered: ignored");
    }

    #[test]
    fn without_game_defined_options_the_file_has_no_custom_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = file_in(dir.path());
        let mut app = settings_app(dir.path());
        app.update();
        app.world_mut().write_message(SaveSettingsRequest);
        app.update();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("custom"));
    }

    #[test]
    fn the_saved_field_of_view_reaches_the_spawned_camera() {
        use crate::player::{Player, spawn_player};
        let dir = tempfile::tempdir().unwrap();
        saved().save_to(&file_in(dir.path())).unwrap();
        let mut app = settings_app(dir.path());
        app.add_systems(Startup, spawn_player);

        app.update();

        let mut cameras = app
            .world_mut()
            .query_filtered::<&Projection, With<Player>>();
        let Projection::Perspective(perspective) = cameras.single(app.world()).unwrap() else {
            panic!("the player camera is perspective");
        };
        assert!((perspective.fov.to_degrees() - 75.0).abs() < 1e-3);
    }
}
