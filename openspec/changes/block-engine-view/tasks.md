# Tasks

- [x] 1. Test: a definition's `engine()` and snapshot equal `from_voxel` (protects the invariant; the removal itself is checked by the compiler).
- [x] 2. Remove the field, the setter, `new` and `empty`; derive in `engine()` and `snapshot()`.
- [x] 3. `examples/content_definitions.rs` without the override; module docs; CHANGELOG (Changed, breaking, migration); `CONTRACT.md` section 7 status.
- [x] 4. fmt, both clippy lanes, `cargo check --all-targets`, `scripts/check-examples.sh`, `cargo test --lib content`, the example; `verify-report.md`.
