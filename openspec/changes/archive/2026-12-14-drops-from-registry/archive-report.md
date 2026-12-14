# Archive — 2026-12-14

Issue #179, released in 0.15.0 (PR #205).

Delta specs applied to `openspec/specs/`:

- `content/spec.md`: 2 requirements.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- The drops `minetest` overrides (stone → cobblestone, wood → log, snow →
  snowballs, coal ore → coal) in a window: they are plain `replace_drops`
  calls, covered by the replace test.
