//! Decoupled sound-effect system for the voxel framework.
//!
//! # Design
//!
//! The audio module is deliberately split into two layers:
//!
//! * **Request layer** ([`SfxPlugin`]) — framework systems translate world
//!   events (voxel broken, voxel placed, …) into [`SfxRequest`] messages. The
//!   convenience [`crate::VoxelPlugin`] includes this layer, so it generates
//!   requests but does not play them.
//! * **Playback layer** ([`DefaultAudioPlugin`]) — consumes [`SfxRequest`]
//!   messages, resolves registered paths through [`SfxConfig`], loads the
//!   assets, and spawns Bevy [`AudioPlayer`] entities. Games can replace this
//!   plugin with a custom playback backend.
//!
//! The playback layer needs the `audio` Cargo feature (on by default), which
//! enables Bevy's `bevy_audio` and `vorbis` features, so it supports Ogg
//! Vorbis assets. The request layer is always available, so a game can omit
//! [`DefaultAudioPlugin`], turn the feature off, or supply another handler.
//!
//! # Integration
//!
//! 1. Add Bevy's asset and audio plugins, normally through `DefaultPlugins`.
//! 2. Put Ogg Vorbis files in the configured Bevy asset source (normally the
//!    `assets/` directory) and populate [`SfxConfig`] with their asset-relative
//!    paths.
//! 3. Add [`SfxPlugin`] directly, or add [`crate::VoxelPlugin`], to register the
//!    request channel and framework request-producing systems.
//! 4. Add [`DefaultAudioPlugin`] for Bevy audio playback, or add a custom plugin
//!    that consumes [`SfxRequest`] messages. [`crate::VoxelPlugin`] does not add
//!    a playback plugin.
//!
//! # Pitch and low-pass filter
//!
//! * [`PitchedSfxRequest`] is a second request message that also carries a
//!   playback speed. [`SfxRequest`] is unchanged and always plays at normal
//!   speed.
//! * [`SfxFilter`] is a resource that low-pass filters ("muffles") the sound
//!   effects played by [`DefaultAudioPlugin`]. It is off by default.
//!
//! ## Example
//!
//! ```no_run
//! use bevy::prelude::*;
//! # #[cfg(feature = "audio")]
//! use voxel_framework::audio::{DefaultAudioPlugin, SfxConfig, SfxEvent, SfxPlugin};
//!
//! # #[cfg(feature = "audio")]
//! fn main() {
//!     let mut sfx_config = SfxConfig::new();
//!     sfx_config.register(SfxEvent::BlockPlace, vec!["sounds/place1.ogg"]);
//!     sfx_config.register(SfxEvent::MiningComplete, vec!["sounds/break1.ogg"]);
//!
//!     App::new()
//!         .add_plugins(DefaultPlugins)
//!         .insert_resource(sfx_config)
//!         .add_plugins(SfxPlugin)
//!         .add_plugins(DefaultAudioPlugin)
//!         .run();
//! }
//! # #[cfg(not(feature = "audio"))]
//! # fn main() {}
//! ```

use std::collections::HashMap;

use bevy::prelude::*;

use crate::interaction::{MiningProgress, VoxelBroken, VoxelPlaced};

#[cfg(feature = "audio")]
mod playback;
#[cfg(feature = "audio")]
pub use playback::DefaultAudioPlugin;

// ─── SfxEvent ─────────────────────────────────────────────────────────────────

/// A category of sound effect that the framework can request.
///
/// Each variant corresponds to a distinct gameplay moment.  Framework systems
/// emit these through [`SfxRequest`]; games map them to asset paths via
/// [`SfxConfig`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SfxEvent {
    /// Emitted while a voxel is being mined: once when mining of the voxel
    /// starts, then every [`SfxConfig::mining_interval`] seconds, never on the
    /// frame it breaks. Requested by [`SfxPlugin`] from `MiningProgress`.
    Mining,
    /// Emitted once when a voxel is fully broken and removed from the world.
    /// Triggered by the `VoxelBroken` message.
    MiningComplete,
    /// Emitted when a voxel is successfully placed into the world.
    /// Triggered by the `VoxelPlaced` message.
    BlockPlace,
    /// Emitted when a drop is collected into the primary container.
    /// Requested by `DropsPlugin` next to each `ItemPickedUp`, at the
    /// position of the drop.
    ItemPickup,
    /// Emitted when the selected hotbar slot changes, by the wheel or by a
    /// number key. Requested by [`SfxPlugin`] from `HotbarSelectionChanged`
    /// (feature `items`).
    HotbarScroll,
    /// Emitted when the pause menu is opened.
    PauseOpen,
    /// Emitted when the pause menu is closed.
    PauseClose,
    /// Emitted on each footstep when the player moves while grounded.
    ///
    /// The inner value is the byte representation of the voxel type underfoot,
    /// allowing games to map different surface types to different sounds.
    Footstep(u8),
    /// Escape hatch for game-specific sounds not covered by the framework
    /// variants.  The inner string is an arbitrary identifier chosen by the
    /// game and must match the key used in [`SfxConfig`].
    Custom(String),
}

impl SfxEvent {
    /// Returns a stable string key for this event used as the `HashMap` key in
    /// [`SfxConfig`].
    pub fn key(&self) -> String {
        match self {
            SfxEvent::Mining => "Mining".to_string(),
            SfxEvent::MiningComplete => "MiningComplete".to_string(),
            SfxEvent::BlockPlace => "BlockPlace".to_string(),
            SfxEvent::ItemPickup => "ItemPickup".to_string(),
            SfxEvent::HotbarScroll => "HotbarScroll".to_string(),
            SfxEvent::PauseOpen => "PauseOpen".to_string(),
            SfxEvent::PauseClose => "PauseClose".to_string(),
            SfxEvent::Footstep(surface) => format!("Footstep:{surface}"),
            SfxEvent::Custom(s) => format!("Custom:{s}"),
        }
    }
}

// ─── SfxRequest ───────────────────────────────────────────────────────────────

/// A request for a sound effect to be played, emitted by framework systems.
///
/// [`SfxPlugin`] adds systems that produce these messages in response to world
/// events.  A playback plugin (e.g. [`DefaultAudioPlugin`] or a custom one)
/// reads them and drives the audio backend.
#[derive(Message, Debug, Clone)]
pub struct SfxRequest {
    /// The sound effect category to play.
    pub event: SfxEvent,
    /// World-space position for spatial (3-D) audio, or `None` for a 2-D / UI
    /// sound that has no position.
    ///
    /// When `Some`, the playback system may attenuate volume and apply panning
    /// based on the listener's position.  When `None`, the sound should be
    /// played at a fixed volume regardless of the camera position.
    pub position: Option<Vec3>,
}

// ─── PitchedSfxRequest ────────────────────────────────────────────────────────

/// A request for a sound effect played at a chosen pitch.
///
/// This is the pitched counterpart of [`SfxRequest`]: the same event and
/// optional position, plus a playback-speed multiplier. It is a separate
/// message so that [`SfxRequest`] keeps its two fields; code that builds or
/// reads [`SfxRequest`] is unaffected. The framework itself never writes this
/// message.
///
/// [`SfxPlugin`] and [`DefaultAudioPlugin`] both register the message.
/// [`DefaultAudioPlugin`] plays it exactly like an [`SfxRequest`] for the same
/// event (same [`SfxConfig`] paths, same round-robin counter, same volume),
/// with the playback speed set to [`PitchedSfxRequest::effective_pitch`]. A
/// custom playback backend that wants pitched sounds must read this message
/// too.
///
/// Pitch is implemented as playback speed: `2.0` plays one octave higher and
/// in half the time, `0.5` one octave lower and twice as long. Pitch cannot be
/// changed without changing the duration.
///
/// The struct is `#[non_exhaustive]`: build it with [`PitchedSfxRequest::new`]
/// and [`PitchedSfxRequest::at`]. The fields can still be read and assigned.
///
/// # Examples
///
/// A sound that rises in pitch on consecutive uses:
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// fn rising_sound(mut streak: Local<u32>, mut sfx: MessageWriter<PitchedSfxRequest>) {
///     let pitch = 1.0 + 0.05 * (*streak).min(12) as f32;
///     *streak += 1;
///     sfx.write(PitchedSfxRequest::new(SfxEvent::ItemPickup, pitch));
/// }
/// ```
#[derive(Message, Debug, Clone)]
#[non_exhaustive]
pub struct PitchedSfxRequest {
    /// The sound effect category to play.
    pub event: SfxEvent,
    /// World-space position, or `None` for a sound without a position. Same
    /// meaning as [`SfxRequest::position`].
    pub position: Option<Vec3>,
    /// Playback-speed multiplier; `1.0` is the unmodified sound.
    ///
    /// The stored value is not validated. Playback uses
    /// [`PitchedSfxRequest::effective_pitch`].
    pub pitch: f32,
}

impl PitchedSfxRequest {
    /// Lowest playback speed [`PitchedSfxRequest::effective_pitch`] returns.
    pub const MIN_PITCH: f32 = 0.1;
    /// Highest playback speed [`PitchedSfxRequest::effective_pitch`] returns.
    pub const MAX_PITCH: f32 = 8.0;

    /// Creates a request without a position.
    pub fn new(event: SfxEvent, pitch: f32) -> Self {
        Self {
            event,
            position: None,
            pitch,
        }
    }

    /// Sets the world-space position of the sound.
    pub fn at(mut self, position: Vec3) -> Self {
        self.position = Some(position);
        self
    }

    /// The playback speed a backend should use for this request.
    ///
    /// A pitch that is NaN, infinite, zero or negative yields `1.0`, so an
    /// invalid value plays the sound unmodified instead of silencing or
    /// breaking it. Any other value is clamped to
    /// [`PitchedSfxRequest::MIN_PITCH`]..=[`PitchedSfxRequest::MAX_PITCH`].
    pub fn effective_pitch(&self) -> f32 {
        if self.pitch.is_finite() && self.pitch > 0.0 {
            self.pitch.clamp(Self::MIN_PITCH, Self::MAX_PITCH)
        } else {
            1.0
        }
    }
}

// ─── SfxFilter ────────────────────────────────────────────────────────────────

/// Global low-pass filter ("muffle") for sound effects.
///
/// [`DefaultAudioPlugin`] initializes this resource with the filter off, which
/// leaves playback exactly as it is without the resource. Set
/// [`SfxFilter::low_pass_hz`] to muffle sound effects, for example while a
/// game state is active, and set it back to `None` to return to normal.
///
/// # What is filtered
///
/// * Only sounds played by [`DefaultAudioPlugin`] from [`SfxRequest`] and
///   [`PitchedSfxRequest`] messages. Audio the game spawns itself is not
///   touched, and a custom playback backend has to read this resource itself.
/// * The filter is chosen when a sound starts. A sound that starts while the
///   filter is on follows later changes of the cutoff, including being turned
///   off, while it plays. A sound that starts while the filter is off stays
///   unfiltered until it ends. Sound effects are short, so in practice the
///   change is heard on the next sounds.
/// * The filter needs Bevy's `AudioPlugin` and `AssetPlugin` (both part of
///   `DefaultPlugins`). Without them the resource is ignored and sounds are
///   requested unfiltered.
///
/// The filter is a second-order (12 dB per octave) low-pass applied per
/// channel. It is implemented in this crate on top of Bevy's audio decoding;
/// no other effects (reverb, high-pass, per-sound filters) are provided.
///
/// While the filter is on, a sound's entity carries an `AudioPlayer` of a
/// private filtered asset type instead of `AudioPlayer<AudioSource>`.
/// `PlaybackSettings`, the optional `Transform` and Bevy's `AudioSink` are
/// the same in both cases.
///
/// The struct is `#[non_exhaustive]`: create it with [`SfxFilter::NONE`],
/// [`SfxFilter::low_pass`] or `default()`, then assign fields.
///
/// # Examples
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// fn muffle(mut filter: ResMut<SfxFilter>) {
///     filter.low_pass_hz = Some(700.0);
/// }
///
/// fn unmuffle(mut filter: ResMut<SfxFilter>) {
///     *filter = SfxFilter::NONE;
/// }
///
/// fn pitched_sound(mut sfx: MessageWriter<PitchedSfxRequest>) {
///     sfx.write(PitchedSfxRequest::new(SfxEvent::ItemPickup, 1.25));
/// }
///
/// # #[cfg(feature = "audio")]
/// # fn main() {
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(SfxPlugin)
///     .add_plugins(DefaultAudioPlugin)
///     .add_systems(Startup, muffle)
///     .add_systems(Update, (pitched_sound, unmuffle))
///     .run();
/// # }
/// # #[cfg(not(feature = "audio"))]
/// # fn main() {}
/// ```
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct SfxFilter {
    /// Cutoff frequency of the low-pass filter in hertz, or `None` for no
    /// filter. Lower values sound more muffled.
    ///
    /// The stored value is not validated. Playback uses
    /// [`SfxFilter::effective_low_pass_hz`].
    pub low_pass_hz: Option<f32>,
}

impl SfxFilter {
    /// No filter. Same as `SfxFilter::default()`.
    pub const NONE: Self = Self { low_pass_hz: None };

    /// Lowest cutoff [`SfxFilter::effective_low_pass_hz`] returns, in hertz.
    pub const MIN_LOW_PASS_HZ: f32 = 20.0;
    /// Highest cutoff [`SfxFilter::effective_low_pass_hz`] returns, in hertz.
    pub const MAX_LOW_PASS_HZ: f32 = 20_000.0;

    /// A low-pass filter with the given cutoff frequency in hertz.
    pub const fn low_pass(cutoff_hz: f32) -> Self {
        Self {
            low_pass_hz: Some(cutoff_hz),
        }
    }

    /// The cutoff a backend should apply, or `None` when nothing is filtered.
    ///
    /// A cutoff that is NaN, infinite, zero or negative yields `None`, so an
    /// invalid value never silences sound effects. Any other value is clamped
    /// to [`SfxFilter::MIN_LOW_PASS_HZ`]..=[`SfxFilter::MAX_LOW_PASS_HZ`].
    /// During playback, a cutoff at or above 45 % of a sound's sample rate is
    /// skipped for that sound, because nothing audible would be removed.
    pub fn effective_low_pass_hz(&self) -> Option<f32> {
        let hz = self.low_pass_hz?;
        if hz.is_finite() && hz > 0.0 {
            Some(hz.clamp(Self::MIN_LOW_PASS_HZ, Self::MAX_LOW_PASS_HZ))
        } else {
            None
        }
    }

    /// Whether [`SfxFilter::effective_low_pass_hz`] is `Some`.
    pub fn is_active(&self) -> bool {
        self.effective_low_pass_hz().is_some()
    }
}

// ─── SfxConfig ────────────────────────────────────────────────────────────────

/// Maps [`SfxEvent`] categories to lists of asset paths.
///
/// Each category can hold multiple paths so the game can register variant
/// sounds (e.g. several digging sounds) and play them in round-robin order.
/// A specific path is selected deterministically by `pick_path` using a
/// caller-supplied seed, making the selection reproducible across frames.
///
/// `SfxConfig` is registered as a `Resource` by [`SfxPlugin`]; insert your
/// populated instance before adding the plugin, or mutate the resource after
/// `App::run` via a startup system.
///
/// # Examples
///
/// ```no_run
/// use voxel_framework::audio::{SfxConfig, SfxEvent};
///
/// let mut config = SfxConfig::new();
/// config.register(SfxEvent::BlockPlace, vec!["sounds/place1.ogg", "sounds/place2.ogg"]);
/// assert_eq!(config.pick_path(&SfxEvent::BlockPlace, 0), Some("sounds/place1.ogg"));
/// assert_eq!(config.pick_path(&SfxEvent::BlockPlace, 1), Some("sounds/place2.ogg"));
/// // Seeds wrap around: seed 2 → index 0 again for a two-entry list.
/// assert_eq!(config.pick_path(&SfxEvent::BlockPlace, 2), Some("sounds/place1.ogg"));
/// ```
#[derive(Resource, Debug, Clone)]
pub struct SfxConfig {
    /// Maps the string key of each [`SfxEvent`] to its registered asset paths.
    ///
    /// Keys are produced by [`SfxEvent::key`].  Prefer using
    /// [`SfxConfig::register`] rather than inserting into this map directly.
    pub sounds: HashMap<String, Vec<String>>,
    /// Master playback volume applied to all sounds, in the range `[0.0, 1.0]`.
    ///
    /// `0.0` is silent; `1.0` is full volume.  Default: `1.0`.  Values outside
    /// `[0.0, 1.0]` are not clamped by the framework — the audio backend
    /// determines how they are handled.
    pub volume: f32,
    /// Seconds of mining between two [`SfxEvent::Mining`] requests.
    ///
    /// [`SfxPlugin`] requests the mining sound when a voxel starts being
    /// mined and again each time this many seconds of mining have elapsed.
    /// NaN, infinite, zero and negative values keep only the first request
    /// of each voxel. Default: `0.25`.
    pub mining_interval: f32,
}

impl SfxConfig {
    /// Creates an empty [`SfxConfig`] with master volume `1.0`.
    pub fn new() -> Self {
        Self {
            sounds: HashMap::new(),
            volume: 1.0,
            mining_interval: 0.25,
        }
    }

    /// Registers one or more asset paths for the given event category.
    ///
    /// Calling this a second time for the same event **replaces** the
    /// existing path list.
    pub fn register(&mut self, event: SfxEvent, paths: Vec<&str>) {
        self.sounds.insert(
            event.key(),
            paths.into_iter().map(|p| p.to_string()).collect(),
        );
    }

    /// Returns all registered paths for an event, or `None` if unregistered.
    pub fn get_paths(&self, event: &SfxEvent) -> Option<&Vec<String>> {
        self.sounds.get(&event.key())
    }

    /// Deterministically picks one path for `event` using `seed`.
    ///
    /// The selection is `paths[seed % paths.len()]`, so the same seed always
    /// produces the same result. Returns `None` if the event has no paths.
    pub fn pick_path(&self, event: &SfxEvent, seed: u64) -> Option<&str> {
        let paths = self.get_paths(event)?;
        if paths.is_empty() {
            return None;
        }
        let index = (seed % paths.len() as u64) as usize;
        Some(paths[index].as_str())
    }
}

impl Default for SfxConfig {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Systems ──────────────────────────────────────────────────────────────────

/// Translates `VoxelBroken` messages into [`SfxRequest`] messages with event
/// [`SfxEvent::MiningComplete`].
///
/// The request carries the broken voxel's world position so that a spatial
/// audio handler can place the sound in 3-D space.  This system is added by
/// [`SfxPlugin`] and runs in the [`Update`] schedule.
pub fn mining_sfx_system(
    mut broken_reader: MessageReader<VoxelBroken>,
    mut sfx_writer: MessageWriter<SfxRequest>,
) {
    for broken in broken_reader.read() {
        sfx_writer.write(SfxRequest {
            event: SfxEvent::MiningComplete,
            position: Some(broken.world_pos),
        });
    }
}

/// Translates `VoxelPlaced` messages into [`SfxRequest`] messages with event
/// [`SfxEvent::BlockPlace`].
///
/// The request carries the placed voxel's world position so that a spatial
/// audio handler can place the sound in 3-D space.  This system is added by
/// [`SfxPlugin`] and runs in the [`Update`] schedule.
pub fn placement_sfx_system(
    mut placed_reader: MessageReader<VoxelPlaced>,
    mut sfx_writer: MessageWriter<SfxRequest>,
) {
    for placed in placed_reader.read() {
        sfx_writer.write(SfxRequest {
            event: SfxEvent::BlockPlace,
            position: Some(placed.world_pos),
        });
    }
}

/// What [`mining_progress_sfx_system`] remembers between frames.
#[derive(Default)]
pub struct MiningSfxState {
    /// Position and progress of the last `MiningProgress` of an unbroken
    /// voxel, or `None` when no voxel is remembered.
    last: Option<(Vec3, f32)>,
    /// Seconds of mining since the last [`SfxEvent::Mining`] request.
    since_request: f32,
}

/// Translates `MiningProgress` messages into [`SfxRequest`] messages with event
/// [`SfxEvent::Mining`].
///
/// One request when a voxel starts being mined, then one each time
/// [`SfxConfig::mining_interval`] seconds of mining have elapsed; none for
/// the message with progress `1.0` (the break frame plays
/// [`SfxEvent::MiningComplete`]). A message for another position, or with
/// lower progress than the previous one (mining stopped and started again),
/// counts as a new voxel. The request carries the voxel's world position.
/// This system is added by [`SfxPlugin`] and runs in the [`Update`] schedule.
pub fn mining_progress_sfx_system(
    time: Res<Time>,
    config: Res<SfxConfig>,
    mut progress_reader: MessageReader<MiningProgress>,
    mut sfx_writer: MessageWriter<SfxRequest>,
    mut state: Local<MiningSfxState>,
) {
    let interval = config.mining_interval;
    let repeats = interval.is_finite() && interval > 0.0;
    let mut timer_advanced = false;
    for progress in progress_reader.read() {
        if progress.progress >= 1.0 {
            state.last = None;
            continue;
        }
        let same_voxel = state.last.is_some_and(|(pos, last_progress)| {
            pos == progress.world_pos && progress.progress >= last_progress
        });
        state.last = Some((progress.world_pos, progress.progress));
        if !same_voxel {
            state.since_request = 0.0;
            timer_advanced = true;
            sfx_writer.write(SfxRequest {
                event: SfxEvent::Mining,
                position: Some(progress.world_pos),
            });
            continue;
        }
        // Several messages in one frame still count the frame's time once.
        if !timer_advanced {
            state.since_request += time.delta_secs();
            timer_advanced = true;
        }
        if repeats && state.since_request >= interval {
            state.since_request = 0.0;
            sfx_writer.write(SfxRequest {
                event: SfxEvent::Mining,
                position: Some(progress.world_pos),
            });
        }
    }
}

/// Translates `HotbarSelectionChanged` messages into [`SfxRequest`] messages
/// with event [`SfxEvent::HotbarScroll`] and no position.
///
/// This system is added by [`SfxPlugin`] and runs in the [`Update`] schedule.
#[cfg(feature = "items")]
pub fn hotbar_sfx_system(
    mut changed_reader: MessageReader<crate::items::HotbarSelectionChanged>,
    mut sfx_writer: MessageWriter<SfxRequest>,
) {
    for _ in changed_reader.read() {
        sfx_writer.write(SfxRequest {
            event: SfxEvent::HotbarScroll,
            position: None,
        });
    }
}

// ─── SfxPlugin ────────────────────────────────────────────────────────────────

/// Core plugin for the framework sound-effect system.
///
/// # What it registers
///
/// * [`SfxConfig`] — initialized as a default resource (all categories empty,
///   volume `1.0`).  Insert a pre-populated instance before adding this plugin
///   to override the defaults.
/// * The [`SfxRequest`] message channel so framework systems can emit requests
///   and game systems can read them.
/// * The [`PitchedSfxRequest`] message channel, which only the game writes.
/// * The `VoxelBroken`, `VoxelPlaced`, `MiningProgress` and (feature
///   `items`) `HotbarSelectionChanged` message channels its systems read, so
///   the plugin works in an app without the mining, placement or hotbar
///   plugins.
/// * [`mining_sfx_system`], [`placement_sfx_system`],
///   [`mining_progress_sfx_system`] and (feature `items`) `hotbar_sfx_system`
///   in the [`Update`] schedule.
///
/// The other framework events are requested where they happen: `Footstep`
/// by the player plugin, `PauseOpen` and `PauseClose` by the pause menu, and
/// `ItemPickup` by `DropsPlugin`.
///
/// # What it does NOT do
///
/// `SfxPlugin` never loads audio assets, never creates audio entities, and
/// never calls into any audio backend. Actual playback is the responsibility
/// of a separate plugin — either [`DefaultAudioPlugin`], which uses Bevy audio,
/// or a custom plugin that reads [`SfxRequest`] events. [`crate::VoxelPlugin`]
/// includes `SfxPlugin`, but it does not include a playback plugin.
pub struct SfxPlugin;

impl Plugin for SfxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SfxConfig>();
        app.add_message::<SfxRequest>();
        app.add_message::<PitchedSfxRequest>();
        // The two systems below read these. The mining and placement plugins
        // register them too, but this plugin must also run without them.
        app.add_message::<VoxelBroken>();
        app.add_message::<VoxelPlaced>();
        app.add_message::<MiningProgress>();
        app.add_systems(
            Update,
            (
                mining_sfx_system,
                placement_sfx_system,
                mining_progress_sfx_system,
            ),
        );
        #[cfg(feature = "items")]
        {
            app.add_message::<crate::items::HotbarSelectionChanged>();
            app.add_systems(Update, hotbar_sfx_system);
        }
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn config_with_paths() -> SfxConfig {
        let mut cfg = SfxConfig::new();
        cfg.register(
            SfxEvent::BlockPlace,
            vec![
                "sounds/place1.ogg",
                "sounds/place2.ogg",
                "sounds/place3.ogg",
            ],
        );
        cfg
    }

    #[test]
    fn test_sfx_config_pick_deterministic() {
        let cfg = config_with_paths();
        let first = cfg.pick_path(&SfxEvent::BlockPlace, 0);
        let second = cfg.pick_path(&SfxEvent::BlockPlace, 0);
        assert_eq!(first, second, "same seed must always produce the same path");
    }

    #[test]
    fn sfx_plugin_runs_without_the_mining_and_placement_plugins() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(SfxPlugin);

        // Its systems read `VoxelBroken` and `VoxelPlaced`; an unregistered
        // message makes the first update panic.
        app.update();
    }

    #[test]
    fn sfx_plugin_turns_world_messages_into_requests_on_its_own() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(SfxPlugin);

        app.world_mut().write_message(VoxelPlaced {
            chunk_coord: IVec3::ZERO,
            local: (0, 0, 0),
            world_pos: Vec3::new(1.0, 2.0, 3.0),
            face_normal: IVec3::Y,
        });
        app.update();

        let requests = app.world().resource::<Messages<SfxRequest>>();
        let mut cursor = requests.get_cursor();
        let read: Vec<_> = cursor.read(requests).collect();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].event, SfxEvent::BlockPlace);
        assert_eq!(read[0].position, Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    // ─── Framework-emitted events (#202) ─────────────────────────────────────

    /// `SfxPlugin` with a `Time` the test advances by hand.
    fn manual_time_app() -> App {
        let mut app = App::new();
        app.init_resource::<Time>().add_plugins(SfxPlugin);
        app
    }

    /// Runs one frame of `dt` seconds after writing `progress` (if any).
    fn mining_frame(app: &mut App, dt: f32, progress: Option<(f32, Vec3)>) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(dt));
        if let Some((progress, world_pos)) = progress {
            app.world_mut()
                .write_message(crate::interaction::MiningProgress {
                    progress,
                    world_pos,
                });
        }
        app.update();
    }

    /// Requests written since the last call, by the reader `cursor`.
    fn new_requests(
        app: &App,
        cursor: &mut bevy::ecs::message::MessageCursor<SfxRequest>,
    ) -> Vec<SfxRequest> {
        let messages = app.world().resource::<Messages<SfxRequest>>();
        cursor.read(messages).cloned().collect()
    }

    /// Frames (counted from 1) in which a `Mining` request was written.
    fn mining_frames(app: &mut App, frames: &[(f32, Option<(f32, Vec3)>)]) -> Vec<usize> {
        let mut cursor = app.world().resource::<Messages<SfxRequest>>().get_cursor();
        let mut with_request = Vec::new();
        for (i, &(dt, progress)) in frames.iter().enumerate() {
            mining_frame(app, dt, progress);
            let mining = new_requests(app, &mut cursor)
                .into_iter()
                .filter(|r| r.event == SfxEvent::Mining)
                .count();
            assert!(mining <= 1, "frame {}: {mining} Mining requests", i + 1);
            if mining == 1 {
                with_request.push(i + 1);
            }
        }
        with_request
    }

    #[test]
    fn mining_interval_defaults_to_a_quarter_second() {
        assert_eq!(SfxConfig::new().mining_interval, 0.25);
    }

    #[test]
    fn first_mining_progress_requests_the_mining_sound_at_the_voxel() {
        let mut app = manual_time_app();
        let mut cursor = app.world().resource::<Messages<SfxRequest>>().get_cursor();
        let pos = Vec3::new(4.5, 5.5, 6.5);
        mining_frame(&mut app, 0.016, Some((0.01, pos)));
        let requests = new_requests(&app, &mut cursor);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].event, SfxEvent::Mining);
        assert_eq!(requests[0].position, Some(pos));
    }

    #[test]
    fn mining_sound_repeats_at_the_interval() {
        let mut app = manual_time_app();
        let pos = Vec3::splat(0.5);
        let frames: Vec<_> = (1..=6)
            .map(|i| (0.1, Some((0.05 * i as f32, pos))))
            .collect();
        assert_eq!(mining_frames(&mut app, &frames), vec![1, 4]);
    }

    #[test]
    fn break_frame_requests_no_mining_sound() {
        let mut app = manual_time_app();
        let pos = Vec3::splat(0.5);
        let frames = [(0.1, Some((0.5, pos))), (0.3, Some((1.0, pos)))];
        assert_eq!(mining_frames(&mut app, &frames), vec![1]);
    }

    #[test]
    fn another_voxel_or_a_restart_requests_the_mining_sound_at_once() {
        let mut app = manual_time_app();
        let a = Vec3::splat(0.5);
        let b = Vec3::new(1.5, 0.5, 0.5);
        let frames = [
            (0.1, Some((0.1, a))),
            // Another position.
            (0.1, Some((0.1, b))),
            (0.1, Some((0.2, b))),
            // Released (no progress), then restarted on the same voxel.
            (0.1, None),
            (0.1, Some((0.05, b))),
            // Mining the next voxel right after breaking one.
            (0.1, Some((1.0, b))),
            (0.1, Some((0.05, a))),
        ];
        assert_eq!(mining_frames(&mut app, &frames), vec![1, 2, 5, 7]);
    }

    #[test]
    fn invalid_mining_interval_keeps_only_the_first_request() {
        for interval in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
            let mut app = manual_time_app();
            app.world_mut().resource_mut::<SfxConfig>().mining_interval = interval;
            let pos = Vec3::splat(0.5);
            let frames: Vec<_> = (1..=10)
                .map(|i| (0.1, Some((0.01 * i as f32, pos))))
                .collect();
            assert_eq!(
                mining_frames(&mut app, &frames),
                vec![1],
                "interval = {interval}"
            );
        }
    }

    #[cfg(feature = "items")]
    #[test]
    fn hotbar_selection_change_requests_the_hotbar_sound() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(SfxPlugin);
        let mut cursor = app.world().resource::<Messages<SfxRequest>>().get_cursor();
        app.world_mut()
            .write_message(crate::items::HotbarSelectionChanged { slot: 3 });
        app.update();
        let requests = new_requests(&app, &mut cursor);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].event, SfxEvent::HotbarScroll);
        assert_eq!(requests[0].position, None);
    }

    #[test]
    fn test_sfx_config_pick_wraps() {
        let cfg = config_with_paths();
        // 3 paths; seed 5 → 5 % 3 = 2 → "sounds/place3.ogg"
        let path = cfg.pick_path(&SfxEvent::BlockPlace, 5);
        assert!(
            path.is_some(),
            "seed > paths.len() must still return a valid path"
        );
        assert_eq!(path.unwrap(), "sounds/place3.ogg");
    }

    #[test]
    fn test_sfx_config_returns_none_for_unregistered_event() {
        let cfg = SfxConfig::new();
        assert!(cfg.pick_path(&SfxEvent::Mining, 0).is_none());
    }

    #[test]
    fn test_sfx_config_get_paths() {
        let cfg = config_with_paths();
        let paths = cfg.get_paths(&SfxEvent::BlockPlace).unwrap();
        assert_eq!(paths.len(), 3);
    }

    #[test]
    fn test_sfx_event_key_custom() {
        let event = SfxEvent::Custom("footstep".to_string());
        assert_eq!(event.key(), "Custom:footstep");
    }

    // ── Pitch and filter values ──────────────────────────────────────────────

    #[test]
    fn pitched_request_builder_sets_fields() {
        let request = PitchedSfxRequest::new(SfxEvent::ItemPickup, 1.5);
        assert_eq!(request.event, SfxEvent::ItemPickup);
        assert_eq!(request.position, None);
        assert_eq!(request.effective_pitch(), 1.5);

        let positioned = request.at(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(positioned.position, Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn invalid_pitch_plays_at_normal_speed() {
        for pitch in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -0.0, -2.0] {
            let request = PitchedSfxRequest::new(SfxEvent::ItemPickup, pitch);
            assert_eq!(request.effective_pitch(), 1.0, "pitch {pitch}");
        }
    }

    #[test]
    fn extreme_pitch_is_clamped() {
        let low = PitchedSfxRequest::new(SfxEvent::ItemPickup, 0.0001);
        let high = PitchedSfxRequest::new(SfxEvent::ItemPickup, 1000.0);
        assert_eq!(low.effective_pitch(), PitchedSfxRequest::MIN_PITCH);
        assert_eq!(high.effective_pitch(), PitchedSfxRequest::MAX_PITCH);
    }

    #[test]
    fn filter_is_off_by_default() {
        assert_eq!(SfxFilter::default(), SfxFilter::NONE);
        assert_eq!(SfxFilter::default().effective_low_pass_hz(), None);
        assert!(!SfxFilter::default().is_active());
    }

    #[test]
    fn invalid_cutoff_disables_the_filter() {
        for hz in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -0.0,
            -500.0,
        ] {
            let filter = SfxFilter::low_pass(hz);
            assert_eq!(filter.effective_low_pass_hz(), None, "cutoff {hz}");
            assert!(!filter.is_active(), "cutoff {hz}");
        }
    }

    #[test]
    fn valid_cutoff_is_kept_and_clamped() {
        assert_eq!(
            SfxFilter::low_pass(800.0).effective_low_pass_hz(),
            Some(800.0)
        );
        assert_eq!(
            SfxFilter::low_pass(1.0).effective_low_pass_hz(),
            Some(SfxFilter::MIN_LOW_PASS_HZ)
        );
        assert_eq!(
            SfxFilter::low_pass(1.0e9).effective_low_pass_hz(),
            Some(SfxFilter::MAX_LOW_PASS_HZ)
        );
    }
}
