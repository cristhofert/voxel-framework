# Headless — delta for `audio-ui-features`

Modifies the requirement "Headless base plugins": the empty storage it
lists for `Font` and `AudioSource` now depends on the `ui` and `audio`
features. The rest of that requirement and the other requirements are
unchanged.

### Requirement: Asset storage follows the features
`HeadlessPlugins` MUST register empty storage for `Mesh`, `Image` and
`StandardMaterial` with every feature combination, for `Font` only with the
`ui` feature, and for `AudioSource` only with the `audio` feature.

#### Scenario: Headless app without UI and audio
- GIVEN the crate built with `--no-default-features`
- WHEN an app adds `HeadlessPlugins::default()` and runs one update
- THEN the update MUST succeed and `Assets<Mesh>` MUST exist
