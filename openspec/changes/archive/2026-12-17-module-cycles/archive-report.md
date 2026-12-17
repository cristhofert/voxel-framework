# Archive — 2026-12-17

Audit item I3 (issue #234), released in 0.16.1 (PR #242, release PR #243).

Delta specs applied to `openspec/specs/`:

- `architecture/spec.md`: the requirement "No new module cycles" replaced
  in place by "No module cycles" (empty baseline, moved types keep their
  paths); its two scenarios kept and the scenario "Moved types keep their
  paths" added.

`README.md`, `CHANGELOG.md` and `CONTRACT.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- An external game compiled against the old paths (covered only by
  `types_moved_to_break_cycles_keep_their_paths` in `tests/prelude_surface.rs`).
- The rustdoc pages of the moved types, page by page.

The MSRV lane, not run locally before the PR, passed in CI on PR #242 and
in the release preflight of 0.16.1.
