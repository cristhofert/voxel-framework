# Tasks

## Tests

- [x] 1. `tests/prelude_surface.rs`: removed names absent from the prelude,
  reachable by module path; a sample of the kept API through the prelude.
  Seen failing with the 51 names listed.

## Core

- [x] 2. Remove the names of `design.md` from `src/prelude.rs`; rewrite its
  module doc.
- [x] 3. `#[doc(hidden)]` on `profile_span!`.

## Docs

- [x] 4. README (module table, occlusion snippet, mentions of removed
  helpers), `AGENTS.md`, `examples/basic_world.md`.
- [x] 5. `CHANGELOG.md` with every removed name and its module path.

## Verify

- [x] 6. fmt, clippy (all features, no default features), `cargo doc`,
  tests in both feature sets, doctests of the prelude; `verify-report.md`.
