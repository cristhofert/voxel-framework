# Tasks: single-atomic-writer

- [x] 1. `atomic_write`: target resolution and checks, symlink following, Windows lexical normalization; new tests.
- [x] 2. Inventory: save through `atomic_write`, load through `resolved_link_target`; remove the `tempfile` writer, `windows_private` and the injection adapter; adapt the tests.
- [x] 3. `Cargo.toml`: `items = []`, drop `tempfile` (optional) and `windows-sys`.
- [x] 4. CI: the Windows job also runs `atomic_write::tests`.
- [x] 5. Docs: CONTRACT §8, README, module doc and rustdoc, `docs/releasing.md`, CHANGELOG.
- [x] 6. Verify: fmt, clippy (both lanes), tests (all / default / no default features), doctests, `cargo doc`, examples; write `verify-report.md`.
