# Archive — 2026-11-28

Implemented and locally verified: chunk meshing is bounded per frame by
`ChunkMeshBudget`, with the backlog in `PendingChunkMeshes` processed nearest
to the viewer first, and `WorldReady` waits for that backlog. The requirements
were merged into `openspec/specs/mesh/spec.md`, the first accepted spec for the
`mesh` capability. `README.md` (new "Meshing budget" section and the loading
section), `CHANGELOG.md` (`[Unreleased]`) and `docs/architecture.md` describe
the behavior. `docs/multiplayer-readiness.md` needed no change: the budget is
a count, so `src/` still has no wall-clock reads.

The change was authored by hand because the `/sdd-*` skills are not installed
in Claude Code; the artifact layout follows the earlier archived changes.

Not verified at archive time: behavior in a real window (GPU upload cost,
smoothness of the loading bar) and the CI-only lanes listed in
`verify-report.md`. No release was prepared.
