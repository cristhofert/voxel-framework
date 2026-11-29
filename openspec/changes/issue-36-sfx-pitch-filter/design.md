# Design

## A second message instead of `SfxRequest::pitch`

The request suggests `SfxRequest::pitch: Option<f32>`. `SfxRequest` has public
fields and is built with struct literals in six places in this crate
(`src/audio`, `src/player`, `src/ui/pause_menu`) and, by design, in games that
request their own sounds. A new field breaks every one of them.

`PitchedSfxRequest` is a separate message with the same event and position plus
`pitch`. It is `#[non_exhaustive]` with `new`/`at`, so more per-request
parameters can be added later without repeating this problem. Both request
kinds go through one loop in `play_sfx_system` and share the round-robin
counter, so mixing them for one event still cycles the variants in order.

Rejected:

- Adding the field and bumping the minor version: breaking, for a feature most
  callers do not use.
- A pitch table in `SfxConfig` per event: the wanted pitch changes per request
  (a rising streak), and `SfxConfig` is also built with public fields.
- A side resource "pitch of the next request for event X": order-dependent and
  unclear when several requests are written in one frame.

Invalid pitches play at normal speed instead of being dropped, so a bad value
is audible as "no pitch" and not as a missing sound. The clamp
(`0.1..=8.0`) keeps the backend away from speeds where its sample-rate
arithmetic degenerates.

## What Bevy 0.18 audio offers

`bevy_audio` 0.18 exposes volume, speed, pause, mute and stereo panning on
`PlaybackSettings` / `AudioSink`. It has no filter or effect API, and the
`rodio` sink inside `AudioSink` is private. What it does expose is the
`Decodable` trait: an asset type can supply its own sample iterator, and
`App::add_audio_source` registers Bevy's playback systems for it. The sample
iterator trait and the sample trait are re-exported as `bevy::audio::Source`
and `bevy::audio::Sample`.

So a real low-pass is possible without a new dependency: `LowPassSfx` (private)
is an asset that holds an `AudioSource` and decodes it through `LowPassSource`,
a wrapper that runs a biquad over the decoded samples. `rodio`'s own
`low_pass` adapter cannot be used because its type cannot be named without
depending on `rodio` directly; the filter is about forty lines here.

Rejected:

- A volume or speed change as a stand-in for "muffled": not what was asked,
  and `SfxConfig::volume` already exists.
- Swapping sound sets (the request's fallback): already possible by calling
  `SfxConfig::register` again; it is now documented in the README, but it
  needs a second set of assets from the game.
- Adding `rodio` or an audio-effects crate as a dependency.

## Chosen at start, adjustable while playing

A sound is decoded by the asset type it was started with, so whether it is
filtered is fixed when it starts. Routing every sound through the filtered
type would allow switching at any time, but would replace
`AudioPlayer<AudioSource>` on every sound for every existing user of
`DefaultAudioPlugin`. The filtered type is therefore used only for sounds
requested while `SfxFilter` is active.

Those sounds do follow the resource afterwards: the effective cutoff is
mirrored each frame into an `Arc<AtomicU32>` (private `SfxFilterShared`) that
every `LowPassSource` reads per sample, recomputing coefficients when it
changes. Clearing the filter makes them pass samples through unchanged, and a
game can sweep the cutoff smoothly.

## Waiting for the source

`Decodable::decoder` only has `&self`, so the filtered asset must own the
bytes, which exist only after the source has loaded. A filtered request spawns
its entity with a private `PendingLowPassSfx` marker instead of an
`AudioPlayer`; `resolve_low_pass_sfx_system` adds the player once the source
is in `Assets<AudioSource>`. One filtered asset per source is cached together
with the source handle, so repeated sounds do not reload from disk or create
new assets. A waiting sound is never played unfiltered, and is despawned if
its source fails to load.

## Installed in `Plugin::finish`

Registering the asset type needs `AssetServer`, and Bevy's playback systems
need `AudioPlugin`. `DefaultAudioPlugin` has no ordering requirement against
`DefaultPlugins` today, and can be built without an audio backend (headless).
The low-pass path is therefore installed in `finish`, and only if both are
present. Without it `play_sfx_system` takes the unfiltered branch, which is
what the absence of the private `SfxFilterShared` resource signals.

## The filter

Second-order Butterworth low-pass (RBJ biquad, Q = 1/sqrt(2)), direct form I,
one history per interleaved channel. It reads the channel count and sample
rate from the wrapped decoder on every sample, so a mid-stream format change
resizes the history and recomputes coefficients. Non-finite input samples are
treated as silence and output is clamped to `-1.0..=1.0`. While no cutoff is
set the history keeps tracking the signal, so enabling the filter mid-sound
does not start from silence.

## Known limits

- Sounds already playing unfiltered when the filter is switched on stay
  unfiltered until they end.
- 12 dB per octave. A steeper muffle needs a cascade; not added without a
  request.
- Coefficients are `f32`; near the 20 Hz lower clamp at high sample rates the
  cutoff is only approximate.
- Seeking a filtered sound through its sink is not supported.
- The filtered-asset cache keeps one source alive per distinct sound played
  filtered, for the lifetime of the app, and does not follow hot-reloaded
  sources.
- `finish` runs when the app is run or finished; an app driven only by manual
  `update` calls without `finish` gets no filter.
- `DefaultAudioPlugin` still spawns its entities with `PlaybackSettings::ONCE`,
  so finished sounds keep their entity. That predates this change and is left
  as is to keep default behavior identical.
- Not heard on an audio device: the filter is verified on sample data and the
  entity wiring in headless tests only.
