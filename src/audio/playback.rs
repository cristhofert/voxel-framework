//! The playback layer: [`DefaultAudioPlugin`] and its low-pass path, built on
//! Bevy audio. Only with the `audio` Cargo feature.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bevy::audio::{AddAudioSource, AudioPlugin, Sample as RodioSample, Source as RodioSource};
use bevy::prelude::*;
use bevy::reflect::TypePath;

use super::{PitchedSfxRequest, SfxConfig, SfxFilter, SfxRequest};

// ─── DefaultAudioPlugin ───────────────────────────────────────────────────────

/// A round-robin counter per SFX key so successive identical events cycle
/// through registered variant paths rather than always picking the same one.
#[derive(Resource, Default)]
struct SfxCounter(HashMap<String, u64>);

/// Ready-to-use audio plugin that plays [`SfxRequest`] and
/// [`PitchedSfxRequest`] messages via Bevy's built-in `bevy_audio` backend.
///
/// For each incoming request, this plugin:
/// 1. Resolves the event key through [`SfxConfig::pick_path`] (round-robin
///    across registered variants).
/// 2. Loads the asset with `AssetServer::load`.
/// 3. Spawns an `(AudioPlayer, PlaybackSettings::ONCE)` entity that Bevy's
///    audio system plays once. The entity is not despawned when the sound
///    ends. The volume comes from [`SfxConfig::volume`] and, for a
///    [`PitchedSfxRequest`], the speed comes from
///    [`PitchedSfxRequest::effective_pitch`].
///
/// The plugin also initializes [`SfxFilter`] (off by default). While that
/// filter is on, new sounds are played through a low-pass filter; see
/// [`SfxFilter`] for what is and is not filtered.
///
/// # Setup
///
/// Register asset paths with [`SfxConfig`] before adding the plugin, or
/// populate them in a startup system:
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::audio::{DefaultAudioPlugin, SfxConfig, SfxEvent, SfxPlugin};
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(SfxPlugin)
///     .add_plugins(DefaultAudioPlugin)
///     .add_systems(Startup, |mut cfg: ResMut<SfxConfig>| {
///         cfg.register(SfxEvent::MiningComplete, vec!["sounds/break.ogg"]);
///         cfg.register(SfxEvent::BlockPlace,     vec!["sounds/place.ogg"]);
///     })
///     .run();
/// ```
///
/// # Missing files
///
/// If an asset path is not found on disk, Bevy logs a warning and skips
/// playback — no panic, no crash.
///
/// # Spatial audio
///
/// When the [`SfxRequest::position`] field is `Some`, the plugin attaches a
/// [`SpatialListener`]-compatible [`Transform`] to the audio entity so Bevy
/// can attenuate volume by distance.  Requires a [`SpatialListener`] on the
/// camera/player entity.
pub struct DefaultAudioPlugin;

impl Plugin for DefaultAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SfxCounter>();
        app.init_resource::<SfxFilter>();
        app.add_message::<PitchedSfxRequest>();
        app.add_systems(Update, play_sfx_system);
    }

    /// Registers the low-pass playback path once every plugin is built, so
    /// the order in which this plugin and Bevy's plugins are added does not
    /// matter. Without Bevy's audio and asset plugins nothing is registered
    /// and [`SfxFilter`] has no effect.
    fn finish(&self, app: &mut App) {
        if app.is_plugin_added::<AudioPlugin>() && app.world().contains_resource::<AssetServer>() {
            app.add_audio_source::<LowPassSfx>();
            install_low_pass_backend(app);
        }
    }
}

/// Adds the resources and systems of the low-pass playback path. The
/// `LowPassSfx` asset type must already be registered.
fn install_low_pass_backend(app: &mut App) {
    app.init_resource::<SfxFilterShared>()
        .init_resource::<LowPassSfxCache>()
        .add_systems(
            Update,
            (
                sync_sfx_filter_system.before(play_sfx_system),
                resolve_low_pass_sfx_system.after(play_sfx_system),
            ),
        );
}

fn play_sfx_system(
    mut sfx_reader: MessageReader<SfxRequest>,
    mut pitched_reader: MessageReader<PitchedSfxRequest>,
    config: Res<SfxConfig>,
    asset_server: Res<AssetServer>,
    mut counter: ResMut<SfxCounter>,
    (filter, low_pass_backend): (Option<Res<SfxFilter>>, Option<Res<SfxFilterShared>>),
    mut commands: Commands,
) {
    let low_pass = low_pass_backend.is_some() && filter.is_some_and(|filter| filter.is_active());

    let plain = sfx_reader
        .read()
        .map(|request| (&request.event, request.position, 1.0_f32));
    let pitched = pitched_reader
        .read()
        .map(|request| (&request.event, request.position, request.effective_pitch()));

    for (event, position, speed) in plain.chain(pitched) {
        let seed = {
            let c = counter.0.entry(event.key()).or_insert(0);
            let s = *c;
            *c = c.wrapping_add(1);
            s
        };
        let Some(path) = config.pick_path(event, seed).map(|p| p.to_owned()) else {
            continue;
        };
        let source: Handle<AudioSource> = asset_server.load(path);
        let mut settings = PlaybackSettings::ONCE;
        settings.volume = bevy::audio::Volume::Linear(config.volume);
        settings.speed = speed;
        let mut entity = if low_pass {
            commands.spawn((PendingLowPassSfx(source), settings))
        } else {
            commands.spawn((AudioPlayer(source), settings))
        };
        if let Some(pos) = position {
            entity.insert(Transform::from_translation(pos));
        }
    }
}

// ─── Low-pass playback path ───────────────────────────────────────────────────

/// The cutoff every playing filtered sound reads: the bits of an `f32` in
/// hertz, where `0.0` means "no filter". Its presence also tells
/// `play_sfx_system` that the low-pass path is installed.
#[derive(Resource, Default)]
struct SfxFilterShared(Arc<AtomicU32>);

/// Filtered asset per source, so repeated sounds reuse one asset. The source
/// handle is kept so the source's id stays valid for as long as the entry.
#[derive(Resource, Default)]
struct LowPassSfxCache(HashMap<AssetId<AudioSource>, (Handle<AudioSource>, Handle<LowPassSfx>)>);

/// A sound waiting for its source to load before it can be played filtered.
#[derive(Component)]
struct PendingLowPassSfx(Handle<AudioSource>);

/// An [`AudioSource`] decoded through `LowPassSource`.
#[derive(Asset, TypePath)]
struct LowPassSfx {
    source: AudioSource,
    cutoff: Arc<AtomicU32>,
}

impl Decodable for LowPassSfx {
    type DecoderItem = f32;
    type Decoder = LowPassSource<<AudioSource as Decodable>::Decoder>;

    fn decoder(&self) -> Self::Decoder {
        LowPassSource::new(self.source.decoder(), self.cutoff.clone())
    }
}

fn sync_sfx_filter_system(filter: Option<Res<SfxFilter>>, shared: Res<SfxFilterShared>) {
    let cutoff_hz = filter
        .and_then(|filter| filter.effective_low_pass_hz())
        .unwrap_or(0.0);
    shared.0.store(cutoff_hz.to_bits(), Ordering::Relaxed);
}

fn resolve_low_pass_sfx_system(
    pending: Query<(Entity, &PendingLowPassSfx)>,
    sources: Res<Assets<AudioSource>>,
    mut filtered: ResMut<Assets<LowPassSfx>>,
    asset_server: Res<AssetServer>,
    shared: Res<SfxFilterShared>,
    mut cache: ResMut<LowPassSfxCache>,
    mut commands: Commands,
) {
    for (entity, pending) in &pending {
        let id = pending.0.id();
        if let Some(source) = sources.get(id) {
            let handle = match cache.0.get(&id) {
                Some((_, handle)) => handle.clone(),
                None => {
                    let handle = filtered.add(LowPassSfx {
                        source: source.clone(),
                        cutoff: shared.0.clone(),
                    });
                    cache.0.insert(id, (pending.0.clone(), handle.clone()));
                    handle
                }
            };
            commands
                .entity(entity)
                .insert(AudioPlayer::<LowPassSfx>(handle))
                .remove::<PendingLowPassSfx>();
        } else if asset_server.load_state(id).is_failed() {
            commands.entity(entity).despawn();
        }
    }
}

/// Normalized biquad coefficients of a second-order Butterworth low-pass.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LowPassCoefficients {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl LowPassCoefficients {
    /// Returns `None` when nothing should be filtered: an invalid cutoff or
    /// sample rate, or a cutoff at or above 45 % of the sample rate.
    fn new(cutoff_hz: f32, sample_rate: u32) -> Option<Self> {
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || sample_rate == 0 {
            return None;
        }
        let sample_rate = sample_rate as f32;
        if cutoff_hz >= sample_rate * 0.45 {
            return None;
        }
        let w0 = std::f32::consts::TAU * cutoff_hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        Some(Self {
            b0: (1.0 - cos) * 0.5 / a0,
            b1: (1.0 - cos) / a0,
            b2: (1.0 - cos) * 0.5 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
        })
    }
}

/// The last two inputs and outputs of one channel.
#[derive(Debug, Clone, Copy, Default)]
struct LowPassHistory {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl LowPassHistory {
    /// Filters one sample. Without coefficients the sample is returned as it
    /// came, but the history keeps running so that switching the filter on in
    /// the middle of a sound does not start from silence.
    fn process(&mut self, coefficients: Option<LowPassCoefficients>, input: f32) -> f32 {
        let x = if input.is_finite() { input } else { 0.0 };
        let filtered = coefficients.map(|c| {
            let y = c.b0 * x + c.b1 * self.x1 + c.b2 * self.x2 - c.a1 * self.y1 - c.a2 * self.y2;
            if y.is_finite() { y.clamp(-1.0, 1.0) } else { x }
        });
        let y = filtered.unwrap_or(x);
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        filtered.unwrap_or(input)
    }
}

/// Low-pass filters `inner`, reading the cutoff from a value shared with
/// [`SfxFilter`] so it can change while the sound plays.
struct LowPassSource<S> {
    inner: S,
    cutoff: Arc<AtomicU32>,
    cutoff_bits: u32,
    sample_rate: u32,
    coefficients: Option<LowPassCoefficients>,
    history: Vec<LowPassHistory>,
    channel: usize,
}

impl<S> LowPassSource<S>
where
    S: RodioSource,
    S::Item: RodioSample,
{
    fn new(inner: S, cutoff: Arc<AtomicU32>) -> Self {
        Self {
            inner,
            cutoff,
            cutoff_bits: 0,
            sample_rate: 0,
            coefficients: None,
            history: Vec::new(),
            channel: 0,
        }
    }
}

impl<S> Iterator for LowPassSource<S>
where
    S: RodioSource,
    S::Item: RodioSample,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let channels = usize::from(self.inner.channels().max(1));
        let sample_rate = self.inner.sample_rate();
        let sample = RodioSample::to_f32(self.inner.next()?);

        if self.history.len() != channels {
            self.history.clear();
            self.history.resize(channels, LowPassHistory::default());
            self.channel = 0;
        }
        let cutoff_bits = self.cutoff.load(Ordering::Relaxed);
        if cutoff_bits != self.cutoff_bits || sample_rate != self.sample_rate {
            self.cutoff_bits = cutoff_bits;
            self.sample_rate = sample_rate;
            self.coefficients = LowPassCoefficients::new(f32::from_bits(cutoff_bits), sample_rate);
        }

        let channel = self.channel;
        self.channel = (channel + 1) % channels;
        let coefficients = self.coefficients;
        Some(self.history[channel].process(coefficients, sample))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S> RodioSource for LowPassSource<S>
where
    S: RodioSource,
    S::Item: RodioSample,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{SfxEvent, SfxPlugin};
    use crate::interaction::{VoxelBroken, VoxelPlaced};

    // ── Playback entities ────────────────────────────────────────────────────

    /// An app that can run the playback systems without an audio device:
    /// Bevy's `AudioPlugin` is not added, so nothing is ever decoded or played.
    fn headless_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<AudioSource>();
        app.add_message::<SfxRequest>();
        let mut config = SfxConfig::new();
        config.register(SfxEvent::ItemPickup, vec!["sounds/pickup.ogg"]);
        config.volume = 0.5;
        app.insert_resource(config);
        app.add_plugins(DefaultAudioPlugin);
        app
    }

    /// Installs what `DefaultAudioPlugin::finish` installs next to Bevy's
    /// `AudioPlugin`, minus Bevy's own playback systems.
    fn headless_app_with_low_pass() -> App {
        let mut app = headless_app();
        app.init_asset::<LowPassSfx>();
        install_low_pass_backend(&mut app);
        app
    }

    struct Spawned {
        settings: PlaybackSettings,
        plain: bool,
        pending: bool,
        filtered: bool,
        translation: Option<Vec3>,
    }

    fn spawned_sounds(app: &mut App) -> Vec<Spawned> {
        let world = app.world_mut();
        let mut query = world.query::<(
            &PlaybackSettings,
            Has<AudioPlayer<AudioSource>>,
            Has<PendingLowPassSfx>,
            Has<AudioPlayer<LowPassSfx>>,
            Option<&Transform>,
        )>();
        query
            .iter(world)
            .map(|(settings, plain, pending, filtered, transform)| Spawned {
                settings: *settings,
                plain,
                pending,
                filtered,
                translation: transform.map(|transform| transform.translation),
            })
            .collect()
    }

    fn shared_cutoff(app: &App) -> f32 {
        f32::from_bits(
            app.world()
                .resource::<SfxFilterShared>()
                .0
                .load(Ordering::Relaxed),
        )
    }

    #[test]
    fn sfx_plugin_registers_pitched_requests() {
        let mut app = App::new();
        app.add_message::<VoxelBroken>();
        app.add_message::<VoxelPlaced>();
        app.add_plugins(SfxPlugin);
        assert!(
            app.world()
                .contains_resource::<bevy::ecs::message::Messages<PitchedSfxRequest>>()
        );
    }

    #[test]
    fn plain_request_plays_with_unchanged_settings() {
        let mut app = headless_app_with_low_pass();
        assert_eq!(*app.world().resource::<SfxFilter>(), SfxFilter::NONE);

        app.world_mut().write_message(SfxRequest {
            event: SfxEvent::ItemPickup,
            position: Some(Vec3::new(4.0, 5.0, 6.0)),
        });
        app.update();

        let sounds = spawned_sounds(&mut app);
        assert_eq!(sounds.len(), 1);
        let sound = &sounds[0];
        assert!(sound.plain && !sound.pending && !sound.filtered);
        assert_eq!(sound.settings.speed, 1.0);
        assert_eq!(sound.settings.volume, bevy::audio::Volume::Linear(0.5));
        assert!(matches!(
            sound.settings.mode,
            bevy::audio::PlaybackMode::Once
        ));
        assert!(!sound.settings.spatial);
        assert_eq!(sound.translation, Some(Vec3::new(4.0, 5.0, 6.0)));
    }

    #[test]
    fn pitched_request_sets_playback_speed() {
        let mut app = headless_app();
        app.world_mut()
            .write_message(PitchedSfxRequest::new(SfxEvent::ItemPickup, 1.5));
        app.world_mut()
            .write_message(PitchedSfxRequest::new(SfxEvent::ItemPickup, f32::NAN).at(Vec3::X));
        app.update();

        let sounds = spawned_sounds(&mut app);
        assert_eq!(sounds.len(), 2);
        let pitched = sounds
            .iter()
            .find(|sound| sound.translation.is_none())
            .expect("the request without a position");
        let invalid = sounds
            .iter()
            .find(|sound| sound.translation == Some(Vec3::X))
            .expect("the request with a position");
        assert!(pitched.plain);
        assert_eq!(pitched.settings.speed, 1.5);
        assert_eq!(pitched.settings.volume, bevy::audio::Volume::Linear(0.5));
        assert!(invalid.plain);
        assert_eq!(invalid.settings.speed, 1.0);
    }

    #[test]
    fn pitched_request_for_unregistered_event_plays_nothing() {
        let mut app = headless_app();
        app.world_mut()
            .write_message(PitchedSfxRequest::new(SfxEvent::Mining, 1.5));
        app.update();
        assert!(spawned_sounds(&mut app).is_empty());
    }

    #[test]
    fn active_filter_holds_the_sound_for_the_low_pass_path() {
        let mut app = headless_app_with_low_pass();
        app.insert_resource(SfxFilter::low_pass(800.0));
        app.world_mut()
            .write_message(PitchedSfxRequest::new(SfxEvent::ItemPickup, 2.0).at(Vec3::Y));
        app.update();

        // The path does not exist, so the source never loads and the sound
        // must not fall back to unfiltered playback.
        let sounds = spawned_sounds(&mut app);
        assert_eq!(sounds.len(), 1);
        let sound = &sounds[0];
        assert!(!sound.plain && !sound.filtered);
        assert!(sound.pending);
        assert_eq!(sound.settings.speed, 2.0);
        assert_eq!(sound.translation, Some(Vec3::Y));
        assert_eq!(shared_cutoff(&app), 800.0);
    }

    #[test]
    fn filtered_sound_whose_source_fails_to_load_is_despawned() {
        let mut app = headless_app_with_low_pass();
        app.insert_resource(SfxFilter::low_pass(800.0));
        app.world_mut()
            .write_message(PitchedSfxRequest::new(SfxEvent::ItemPickup, 1.0));
        app.update();
        assert_eq!(spawned_sounds(&mut app).len(), 1);

        // The load fails on a background task; give it a bounded time.
        for _ in 0..500 {
            if spawned_sounds(&mut app).is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            app.update();
        }
        assert!(
            spawned_sounds(&mut app).is_empty(),
            "a sound that can never be decoded must not wait forever"
        );
    }

    #[test]
    fn loaded_source_is_played_through_the_filtered_asset() {
        let mut app = headless_app_with_low_pass();
        let bytes: Arc<[u8]> = Arc::from(vec![1_u8, 2, 3]);
        let source = app
            .world_mut()
            .resource_mut::<Assets<AudioSource>>()
            .add(AudioSource {
                bytes: bytes.clone(),
            });
        let settings = PlaybackSettings::ONCE.with_speed(1.5);
        let first = app
            .world_mut()
            .spawn((PendingLowPassSfx(source.clone()), settings))
            .id();
        let second = app
            .world_mut()
            .spawn((PendingLowPassSfx(source.clone()), settings))
            .id();
        app.update();

        let sounds = spawned_sounds(&mut app);
        assert_eq!(sounds.len(), 2);
        for sound in &sounds {
            assert!(sound.filtered && !sound.pending && !sound.plain);
            assert_eq!(sound.settings.speed, 1.5);
        }

        let first_handle = app
            .world()
            .get::<AudioPlayer<LowPassSfx>>(first)
            .expect("filtered player")
            .0
            .clone();
        let second_handle = app
            .world()
            .get::<AudioPlayer<LowPassSfx>>(second)
            .expect("filtered player")
            .0
            .clone();
        assert_eq!(first_handle, second_handle, "one filtered asset per source");

        let shared = app.world().resource::<SfxFilterShared>().0.clone();
        let filtered = app
            .world()
            .resource::<Assets<LowPassSfx>>()
            .get(&first_handle)
            .expect("filtered asset");
        assert!(Arc::ptr_eq(&filtered.source.bytes, &bytes));
        assert!(Arc::ptr_eq(&filtered.cutoff, &shared));
    }

    #[test]
    fn invalid_cutoff_plays_unfiltered() {
        for hz in [f32::NAN, -100.0, 0.0] {
            let mut app = headless_app_with_low_pass();
            app.insert_resource(SfxFilter::low_pass(hz));
            app.world_mut().write_message(SfxRequest {
                event: SfxEvent::ItemPickup,
                position: None,
            });
            app.update();

            let sounds = spawned_sounds(&mut app);
            assert_eq!(sounds.len(), 1, "cutoff {hz}");
            assert!(sounds[0].plain && !sounds[0].pending, "cutoff {hz}");
            assert_eq!(shared_cutoff(&app), 0.0, "cutoff {hz}");
        }
    }

    #[test]
    fn missing_filter_resource_plays_unfiltered() {
        let mut app = headless_app_with_low_pass();
        app.insert_resource(SfxFilter::low_pass(800.0));
        app.update();
        assert_eq!(shared_cutoff(&app), 800.0);

        app.world_mut().remove_resource::<SfxFilter>();
        app.world_mut().write_message(SfxRequest {
            event: SfxEvent::ItemPickup,
            position: None,
        });
        app.update();

        let sounds = spawned_sounds(&mut app);
        assert_eq!(sounds.len(), 1);
        assert!(sounds[0].plain && !sounds[0].pending);
        assert_eq!(shared_cutoff(&app), 0.0);
    }

    #[test]
    fn filter_without_audio_backend_plays_unfiltered() {
        let mut app = headless_app();
        app.insert_resource(SfxFilter::low_pass(800.0));
        // `finish` must not register the low-pass path without `AudioPlugin`.
        app.finish();
        app.cleanup();
        assert!(!app.world().contains_resource::<SfxFilterShared>());

        app.world_mut().write_message(SfxRequest {
            event: SfxEvent::ItemPickup,
            position: None,
        });
        app.update();

        let sounds = spawned_sounds(&mut app);
        assert_eq!(sounds.len(), 1);
        assert!(sounds[0].plain && !sounds[0].pending);
    }

    // ── Low-pass signal processing ───────────────────────────────────────────

    struct TestSignal {
        samples: std::vec::IntoIter<f32>,
        channels: u16,
        sample_rate: u32,
    }

    impl Iterator for TestSignal {
        type Item = f32;

        fn next(&mut self) -> Option<f32> {
            self.samples.next()
        }
    }

    impl RodioSource for TestSignal {
        fn current_frame_len(&self) -> Option<usize> {
            None
        }

        fn channels(&self) -> u16 {
            self.channels
        }

        fn sample_rate(&self) -> u32 {
            self.sample_rate
        }

        fn total_duration(&self) -> Option<Duration> {
            None
        }
    }

    const TEST_RATE: u32 = 44_100;

    fn sine(frequency_hz: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| (std::f32::consts::TAU * frequency_hz * i as f32 / TEST_RATE as f32).sin())
            .collect()
    }

    fn cutoff_cell(cutoff_hz: f32) -> Arc<AtomicU32> {
        Arc::new(AtomicU32::new(cutoff_hz.to_bits()))
    }

    fn filter_mono(samples: Vec<f32>, cutoff: Arc<AtomicU32>) -> Vec<f32> {
        let signal = TestSignal {
            samples: samples.into_iter(),
            channels: 1,
            sample_rate: TEST_RATE,
        };
        LowPassSource::new(signal, cutoff).collect()
    }

    /// Root mean square of the second half, after the filter has settled.
    fn settled_rms(samples: &[f32]) -> f32 {
        let tail = &samples[samples.len() / 2..];
        (tail.iter().map(|sample| sample * sample).sum::<f32>() / tail.len() as f32).sqrt()
    }

    #[test]
    fn low_pass_attenuates_high_frequencies_and_keeps_low_ones() {
        let high = sine(8_000.0, 8_820);
        let low = sine(100.0, 8_820);
        let high_out = filter_mono(high.clone(), cutoff_cell(500.0));
        let low_out = filter_mono(low.clone(), cutoff_cell(500.0));

        assert_eq!(high_out.len(), high.len());
        assert!(
            settled_rms(&high_out) < 0.05 * settled_rms(&high),
            "8 kHz must be strongly attenuated by a 500 Hz low-pass"
        );
        let low_ratio = settled_rms(&low_out) / settled_rms(&low);
        assert!(
            (0.9..=1.05).contains(&low_ratio),
            "100 Hz must pass a 500 Hz low-pass, got ratio {low_ratio}"
        );
    }

    #[test]
    fn low_pass_without_cutoff_is_the_identity() {
        let input = sine(8_000.0, 512);
        assert_eq!(filter_mono(input.clone(), cutoff_cell(0.0)), input);
        // A cutoff the sample rate cannot represent is skipped as well.
        assert_eq!(filter_mono(input.clone(), cutoff_cell(20_000.0)), input);
        // The cell is trusted to hold a sanitized value, but must not break.
        assert_eq!(filter_mono(input.clone(), cutoff_cell(f32::NAN)), input);
    }

    #[test]
    fn low_pass_follows_cutoff_changes_while_playing() {
        let input = sine(8_000.0, 8_820);
        let cutoff = cutoff_cell(0.0);
        let signal = TestSignal {
            samples: input.clone().into_iter(),
            channels: 1,
            sample_rate: TEST_RATE,
        };
        let mut source = LowPassSource::new(signal, cutoff.clone());

        let unfiltered: Vec<f32> = source.by_ref().take(2_940).collect();
        assert_eq!(unfiltered, input[..2_940]);

        cutoff.store(500.0_f32.to_bits(), Ordering::Relaxed);
        let filtered: Vec<f32> = source.by_ref().take(2_940).collect();
        assert!(settled_rms(&filtered) < 0.05 * settled_rms(&input));

        cutoff.store(0.0_f32.to_bits(), Ordering::Relaxed);
        let restored: Vec<f32> = source.collect();
        assert_eq!(restored, input[5_880..]);
    }

    #[test]
    fn low_pass_filters_each_channel_separately() {
        // Left: a constant level. Right: the fastest possible alternation.
        let frames = 4_410;
        let samples: Vec<f32> = (0..frames)
            .flat_map(|frame| [0.5, if frame % 2 == 0 { 1.0 } else { -1.0 }])
            .collect();
        let signal = TestSignal {
            samples: samples.into_iter(),
            channels: 2,
            sample_rate: TEST_RATE,
        };
        let output: Vec<f32> = LowPassSource::new(signal, cutoff_cell(500.0)).collect();

        assert_eq!(output.len(), frames * 2);
        let left = output[output.len() - 2];
        let right = output[output.len() - 1];
        assert!(
            (left - 0.5).abs() < 0.01,
            "constant level must pass, got {left}"
        );
        assert!(
            right.abs() < 0.01,
            "alternation must be removed, got {right}"
        );
    }

    #[test]
    fn low_pass_output_stays_finite_for_bad_input() {
        let mut input = sine(100.0, 256);
        input[10] = f32::NAN;
        input[20] = f32::INFINITY;
        let output = filter_mono(input, cutoff_cell(500.0));
        assert!(output.iter().all(|sample| sample.is_finite()));
        assert!(output.iter().all(|sample| (-1.0..=1.0).contains(sample)));
    }

    #[test]
    fn low_pass_reports_the_inner_format() {
        let signal = TestSignal {
            samples: vec![0.0; 4].into_iter(),
            channels: 2,
            sample_rate: 22_050,
        };
        let source = LowPassSource::new(signal, cutoff_cell(500.0));
        assert_eq!(source.channels(), 2);
        assert_eq!(source.sample_rate(), 22_050);
        assert_eq!(source.current_frame_len(), None);
        assert_eq!(source.total_duration(), None);
    }

    #[test]
    fn coefficients_reject_values_that_cannot_filter() {
        assert!(LowPassCoefficients::new(500.0, TEST_RATE).is_some());
        assert_eq!(LowPassCoefficients::new(500.0, 0), None);
        assert_eq!(LowPassCoefficients::new(0.0, TEST_RATE), None);
        assert_eq!(LowPassCoefficients::new(-1.0, TEST_RATE), None);
        assert_eq!(LowPassCoefficients::new(f32::NAN, TEST_RATE), None);
        assert_eq!(LowPassCoefficients::new(f32::INFINITY, TEST_RATE), None);
        assert_eq!(LowPassCoefficients::new(22_050.0, TEST_RATE), None);
    }
}
