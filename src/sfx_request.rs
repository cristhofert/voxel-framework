//! The sound effect request messages.
//!
//! Gameplay modules (drops, the player) write these and the `audio` module
//! reads them, so they live below both. They are re-exported at their public
//! path, `voxel_framework::audio`.

use bevy::prelude::*;

// ─── SfxEvent ─────────────────────────────────────────────────────────────────

/// A category of sound effect that the framework can request.
///
/// Each variant corresponds to a distinct gameplay moment.  Framework systems
/// emit these through [`SfxRequest`]; games map them to asset paths via
/// [`SfxConfig`](crate::audio::SfxConfig).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SfxEvent {
    /// Emitted while a voxel is being mined: once when mining of the voxel
    /// starts, then every [`SfxConfig::mining_interval`](crate::audio::SfxConfig::mining_interval) seconds, never on the
    /// frame it breaks. Requested by [`SfxPlugin`](crate::audio::SfxPlugin) from `MiningProgress`.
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
    /// number key. Requested by [`SfxPlugin`](crate::audio::SfxPlugin) from `HotbarSelectionChanged`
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
    /// game and must match the key used in [`SfxConfig`](crate::audio::SfxConfig).
    Custom(String),
}

impl SfxEvent {
    /// Returns a stable string key for this event used as the `HashMap` key in
    /// [`SfxConfig`](crate::audio::SfxConfig).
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
/// [`SfxPlugin`](crate::audio::SfxPlugin) adds systems that produce these messages in response to world
/// events.  A playback plugin (e.g. [`DefaultAudioPlugin`](crate::audio::DefaultAudioPlugin) or a custom one)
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
/// [`SfxPlugin`](crate::audio::SfxPlugin) and [`DefaultAudioPlugin`](crate::audio::DefaultAudioPlugin) both register the message.
/// [`DefaultAudioPlugin`](crate::audio::DefaultAudioPlugin) plays it exactly like an [`SfxRequest`] for the same
/// event (same [`SfxConfig`](crate::audio::SfxConfig) paths, same round-robin counter, same volume),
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
