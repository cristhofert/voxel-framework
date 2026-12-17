# Audio Specification

## Purpose

Define the sound effect requests of the framework (`src/audio/`). This spec covers pitched requests and the global low-pass filter; the rest of the audio module has no accepted requirements yet.

Source of truth: this file. Last updated by archive of `audio-ui-features` on 2026-12-17.

## Requirements

### Requirement: Pitched sound-effect requests
`PitchedSfxRequest` MUST carry an event, an optional position and a pitch, and MUST be constructible with `new(event, pitch)` (no position) and `at(position)`. `SfxPlugin` and `DefaultAudioPlugin` MUST each register the message. `effective_pitch` MUST return `1.0` for a pitch that is NaN, infinite, zero or negative, and otherwise the pitch clamped to `MIN_PITCH..=MAX_PITCH`.

`DefaultAudioPlugin` MUST play a `PitchedSfxRequest` like an `SfxRequest` for the same event, with `PlaybackSettings::speed` set to `effective_pitch`. An `SfxRequest` MUST keep playing with speed `1.0`, the volume of `SfxConfig`, mode `Once`, and a `Transform` only when it has a position. A request whose event has no registered path MUST play nothing.

#### Scenario: Builder
- GIVEN `PitchedSfxRequest::new(event, 1.5)`
- WHEN it is read, and then given a position with `at`
- THEN it MUST hold the event, no position and an effective pitch of `1.5`, and afterwards the given position

#### Scenario: Invalid pitch
- GIVEN a pitch of NaN, positive or negative infinity, zero, negative zero or a negative number
- WHEN `effective_pitch` is called
- THEN it MUST return `1.0`

#### Scenario: Extreme pitch
- GIVEN a pitch far below `MIN_PITCH` and one far above `MAX_PITCH`
- WHEN `effective_pitch` is called
- THEN it MUST return `MIN_PITCH` and `MAX_PITCH`

#### Scenario: SfxPlugin registers the message
- GIVEN an app with `SfxPlugin`
- WHEN the plugin is built
- THEN the `PitchedSfxRequest` message storage MUST exist

#### Scenario: Plain request unchanged
- GIVEN `DefaultAudioPlugin`, the default `SfxFilter` and a positioned `SfxRequest`
- WHEN a frame runs
- THEN one entity MUST carry `AudioPlayer<AudioSource>`, speed `1.0`, the configured volume, mode `Once`, no spatial flag and a `Transform` at the position

#### Scenario: Pitched request
- GIVEN `DefaultAudioPlugin` and two pitched requests, one with pitch `1.5` and one with a NaN pitch and a position
- WHEN a frame runs
- THEN both MUST be played unfiltered, the first with speed `1.5` and the configured volume, the second with speed `1.0`

#### Scenario: Unregistered event
- GIVEN a pitched request for an event without registered paths
- WHEN a frame runs
- THEN no audio entity MUST be spawned

### Requirement: Global low-pass filter for sound effects
`DefaultAudioPlugin` MUST initialize an `SfxFilter` resource without replacing one the game inserted earlier. Its default MUST be no filter and MUST equal `SfxFilter::NONE`. `effective_low_pass_hz` MUST return `None` when the cutoff is absent, NaN, infinite, zero or negative, and otherwise the cutoff clamped to `MIN_LOW_PASS_HZ..=MAX_LOW_PASS_HZ`.

The low-pass playback path MUST be installed only when Bevy's `AudioPlugin` and an `AssetServer` are present once all plugins are built. When it is installed and `SfxFilter` is active at the time a sound is requested, the sound MUST be played through a filtered audio asset built from the loaded source, with the same `PlaybackSettings` and optional `Transform`, and MUST NOT be played unfiltered while its source is still loading. Sounds of one source SHOULD share one filtered asset. A sound whose source fails to load MUST be despawned. In every other case — filter off, invalid cutoff, resource removed, path not installed — sounds MUST be played exactly as without the filter.

A filtered sound MUST read the current effective cutoff while it plays: a changed cutoff MUST be applied to the following samples, and no cutoff MUST pass samples through unchanged. The filter MUST attenuate content above the cutoff, MUST pass content well below it, MUST treat channels independently, MUST report the channel count, sample rate, frame length and duration of the sound it wraps, and MUST produce finite samples within `-1.0..=1.0` while filtering. A cutoff at or above 45 % of the sample rate MUST be treated as no filter.

#### Scenario: Default
- GIVEN `SfxFilter::default()`
- WHEN it is inspected
- THEN it MUST equal `SfxFilter::NONE`, have no effective cutoff and be inactive

#### Scenario: Invalid cutoff value
- GIVEN a cutoff of NaN, positive or negative infinity, zero, negative zero or a negative number
- WHEN `effective_low_pass_hz` is called
- THEN it MUST return `None` and the filter MUST be inactive

#### Scenario: Valid cutoff value
- GIVEN cutoffs of 800 Hz, 1 Hz and 1e9 Hz
- WHEN `effective_low_pass_hz` is called
- THEN it MUST return 800 Hz, `MIN_LOW_PASS_HZ` and `MAX_LOW_PASS_HZ`

#### Scenario: Active filter holds the sound
- GIVEN the low-pass path, `SfxFilter::low_pass(800.0)` and a positioned pitched request whose source is not loaded
- WHEN a frame runs
- THEN one entity MUST wait for the low-pass path with the requested speed and position, MUST NOT carry `AudioPlayer<AudioSource>`, and the shared cutoff MUST be 800 Hz

#### Scenario: Source fails to load
- GIVEN an active filter and a request whose asset path cannot be loaded
- WHEN frames run until the load has failed
- THEN the waiting entity MUST be despawned

#### Scenario: Loaded source
- GIVEN the low-pass path and two waiting sounds of one loaded source
- WHEN a frame runs
- THEN both MUST carry an `AudioPlayer` of the same filtered asset, keep their `PlaybackSettings`, no longer wait, and the asset MUST hold the source's bytes and the shared cutoff

#### Scenario: Invalid cutoff at playback
- GIVEN the low-pass path and a cutoff of NaN, a negative number or zero
- WHEN an `SfxRequest` is played
- THEN it MUST be played with `AudioPlayer<AudioSource>` and the shared cutoff MUST be "no filter"

#### Scenario: Resource removed
- GIVEN the low-pass path with an active filter that has been applied for a frame
- WHEN `SfxFilter` is removed and an `SfxRequest` is played
- THEN it MUST be played with `AudioPlayer<AudioSource>` and the shared cutoff MUST be "no filter"

#### Scenario: No audio backend
- GIVEN `DefaultAudioPlugin` without Bevy's `AudioPlugin` and an active filter
- WHEN the plugins are finished and an `SfxRequest` is played
- THEN the low-pass path MUST NOT be installed and the sound MUST be played with `AudioPlayer<AudioSource>`

#### Scenario: Frequency response
- GIVEN a 500 Hz cutoff at a 44.1 kHz sample rate
- WHEN an 8 kHz sine and a 100 Hz sine are filtered
- THEN the output MUST have as many samples as the input, the settled 8 kHz level MUST be below 5 % of the input and the settled 100 Hz level MUST be within 90–105 % of the input

#### Scenario: No cutoff is the identity
- GIVEN a shared cutoff of "no filter", of 20 kHz at a 44.1 kHz sample rate, or of NaN
- WHEN a signal is filtered
- THEN the output MUST equal the input sample for sample

#### Scenario: Cutoff changes while playing
- GIVEN a playing 8 kHz sine with no cutoff
- WHEN the shared cutoff is set to 500 Hz and later cleared
- THEN the samples before the change MUST equal the input, the samples after it MUST be attenuated below 5 %, and the samples after clearing MUST equal the input again

#### Scenario: Channels
- GIVEN a stereo signal with a constant left channel and a right channel alternating every sample
- WHEN it is filtered at 500 Hz
- THEN the left channel MUST settle on its constant and the right channel MUST settle near zero

#### Scenario: Bad input samples
- GIVEN a signal containing NaN and infinite samples
- WHEN it is filtered
- THEN every output sample MUST be finite and within `-1.0..=1.0`

#### Scenario: Reported format
- GIVEN a wrapped stereo sound at 22.05 kHz with unknown frame length and duration
- WHEN the filtered sound is asked for its format
- THEN it MUST report the same channel count, sample rate, frame length and duration

#### Scenario: Coefficients
- GIVEN a cutoff or sample rate that cannot filter (zero rate; zero, negative, NaN or infinite cutoff; cutoff at half the sample rate)
- WHEN coefficients are computed
- THEN none MUST be produced, while 500 Hz at 44.1 kHz MUST produce some

### Requirement: Mining sound while a voxel is mined
`SfxPlugin` MUST write an `SfxRequest` with `SfxEvent::Mining` at the voxel's position on the first `MiningProgress` of a voxel, and then each time `SfxConfig::mining_interval` seconds of mining have elapsed since the last one. A `MiningProgress` for a different position, or with lower progress than the previous one, MUST count as a new voxel. It MUST NOT write `Mining` for a `MiningProgress` with progress `1.0`. A non-finite or non-positive interval MUST keep only the first request of each voxel. The default interval SHALL be `0.25` seconds.

#### Scenario: Start of mining
- GIVEN `SfxPlugin`
- WHEN the first `MiningProgress` of a voxel arrives
- THEN one `Mining` request at that voxel's position MUST be written

#### Scenario: Repeats at the interval
- GIVEN an interval of 0.25 s and mining of one voxel in frames of 0.1 s
- WHEN six frames of progress arrive
- THEN `Mining` MUST be written in the first and the fourth frame only

#### Scenario: Break frame
- GIVEN mining in progress
- WHEN a `MiningProgress` with progress `1.0` arrives
- THEN no `Mining` request MUST be written for it

#### Scenario: New voxel
- GIVEN a `Mining` request for one voxel in the previous frame
- WHEN progress arrives for another position, or restarts lower on the same one
- THEN a `Mining` request MUST be written immediately

#### Scenario: Invalid interval
- GIVEN `mining_interval` NaN, infinite, zero or negative
- WHEN a voxel is mined for several frames
- THEN only its first `Mining` request MUST be written

### Requirement: Hotbar sound on selection change
With the `items` feature, `SfxPlugin` MUST write one `SfxRequest` with `SfxEvent::HotbarScroll` and no position for each `HotbarSelectionChanged`.

#### Scenario: Slot change
- GIVEN `SfxPlugin`
- WHEN a `HotbarSelectionChanged` is written
- THEN one `HotbarScroll` request MUST be written

### Requirement: Pickup sound
`DropsPlugin<V, I>` MUST write one `SfxRequest` with `SfxEvent::ItemPickup` at the position of the drop each time it writes `ItemPickedUp<I>`, and none when nothing was added to the container.

#### Scenario: Drop collected
- GIVEN a drop next to the item collector and room in the primary container
- WHEN the drop is collected
- THEN one `ItemPickup` request at the drop's position MUST be written

#### Scenario: Full container
- GIVEN a full primary container
- WHEN the collector touches a drop
- THEN no `ItemPickup` request MUST be written

### Requirement: Audio playback behind the `audio` feature
The crate MUST have a Cargo feature `audio`, enabled by default, that is
the only way the crate enables Bevy's `bevy_audio` and `vorbis` features.
`DefaultAudioPlugin` MUST exist only with it. `SfxPlugin`, `SfxEvent`,
`SfxRequest`, `PitchedSfxRequest`, `SfxConfig` and `SfxFilter` MUST exist
with every feature combination, at the same paths, and
`SfxPlugin` MUST behave the same with and without `audio`.

#### Scenario: Requests without playback
- GIVEN the crate built without the `audio` feature
- WHEN an app adds `SfxPlugin` and a `VoxelPlaced` message is written
- THEN one `SfxRequest` with `SfxEvent::BlockPlace` MUST be written

#### Scenario: No audio backend in the dependency graph
- GIVEN the crate built with `--no-default-features`
- WHEN its normal dependency graph is listed
- THEN it MUST NOT contain `bevy_audio`, `rodio`, `cpal` or `alsa-sys`
