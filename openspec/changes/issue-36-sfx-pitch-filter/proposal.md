# Pitch per request and a global low-pass filter for sound effects

Request #36: `SfxRequest` carries an event and an optional position. A game
wants a sound that rises in pitch on consecutive uses, and all sound effects to
sound muffled while one of its states is active. The framework provides the
tool; assets, values and timing stay in the game.

Scope:

- `PitchedSfxRequest { event, position, pitch }`: a second request message
  with a playback-speed multiplier, built with `new` and `at`. Registered by
  `SfxPlugin` and `DefaultAudioPlugin`, played by `DefaultAudioPlugin`.
- `SfxFilter { low_pass_hz }`: a resource initialized by `DefaultAudioPlugin`,
  off by default. While it holds a valid cutoff, the sounds that plugin starts
  are low-pass filtered.
- Out of scope: music or looping sounds, filtering audio the game spawns
  itself, other effects (reverb, high-pass), pitch without a change of
  duration, per-sound filters, spatial audio changes, fixing the lifetime of
  the audio entities `DefaultAudioPlugin` spawns.

Consumer impact: additive. `SfxRequest` is not changed, so struct literals in
the crate and in consumers keep compiling. With the filter off and no pitched
requests, `DefaultAudioPlugin` spawns the same entities as before. While the
filter is on, a sound's entity carries an `AudioPlayer` of a private asset type
instead of `AudioPlayer<AudioSource>`. A custom playback backend sees nothing
new unless it reads `PitchedSfxRequest` and `SfxFilter` itself.

Deviations from the request's suggestion: pitch is a new message instead of
`SfxRequest::pitch`, because a new field would break every struct literal; see
`design.md`. The filter is the suggested resource with the suggested field.

Affected modules: `src/audio/mod.rs`, `src/prelude.rs`.

Rollback: revert the change, or leave `SfxFilter` at its default and do not
write `PitchedSfxRequest`.

Substantial because it adds public types and systems. SDD files are maintained
directly because the referenced SDD skills are not installed in this
environment.
