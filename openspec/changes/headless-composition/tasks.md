# Tasks

## Tests first

- [x] 1. `tests/headless.rs`: the full composition on `HeadlessPlugins`
  generates the origin chunk; without generation the generator is never
  called and inserted chunks stay; Escape through `KeyboardInput` opens the
  pause menu; mouse messages are registered. Watched it fail to compile
  (`HeadlessPlugins` missing).

## Core

- [x] 2. `src/headless.rs`: `HeadlessPlugins`, `HeadlessAssetsPlugin`,
  `GenerationOffPlugin`; `src/lib.rs` module; prelude re-exports.
- [x] 3. Convenience markers in `src/plugin_category.rs`.

## Docs

- [x] 4. Rustdoc with a doctest, README section, AGENTS.md, CHANGELOG
  `[Unreleased]`.

## Verify

- [x] 5. fmt, both clippy lanes, `cargo doc --no-deps --all-features`, tests
  with all features and with no default features, doctests of `headless`;
  `verify-report.md`.
