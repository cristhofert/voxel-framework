# Audio — delta for `audio-ui-features`

Adds a requirement on the `audio` Cargo feature to the `audio` capability.
Existing requirements are unchanged; the ones about playback by
`DefaultAudioPlugin` (including the `SfxFilter` low-pass) now apply when
the `audio` feature is enabled.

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
