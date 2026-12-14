# Archive — 2026-12-14

Issue #183, released in 0.15.0 (PR #213).

Delta specs applied to `openspec/specs/`:

- `prelude/spec.md` (new capability): 3 requirements.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Nothing is drawn by this change, so no screenshots.
- `scripts/check-examples.sh` was not run: no example source changed
  (only `examples/basic_world.md`), and clippy `--all-targets` compiled them
  with every feature and with none.
- The README code blocks are not compiled by any test; the changed snippet
  (occlusion) was checked by reading it.
- MSRV 1.89 lane not run locally; the change only removes `use` items.
