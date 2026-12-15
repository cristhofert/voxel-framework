# Archive — 2026-12-15

Issue #229, released in 0.15.1 (PR #230, release PR #231).

Delta specs applied to `openspec/specs/`:

- `hud/spec.md`: 2 requirements (Hotbar placement, Smooth edges in
  perspective).

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- The render-world rewrite and the atlas sampler switch have no automated
  test (they need a GPU); checked with screenshots only.
- Other resolutions and scale factors, `hotbar_tilt_deg` other than 0, a
  14-slot bar, and the game itself.
- The full doctest suite (only the visor and hotbar doctests ran).
