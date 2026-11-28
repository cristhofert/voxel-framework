# Tasks

## 1. Measure

- [x] 1.1 Headless probe of per-update time during the initial load, with and without meshing and occlusion (the ignored `load_pacing_probe` test in `tests/integration_tests.rs`, ignored).

## 2. Budget

- [x] 2.1 `ChunkMeshBudget`, `PendingChunkMeshes`; tests seen failing first.
- [x] 2.2 `chunk_mesh_system` queues, deduplicates, bounds and prioritizes; all-air chunks skipped before neighbour work and not counted.
- [x] 2.3 `MeshSystems` set; `MeshPlugin` installs the resources; prelude exports.

## 3. Readiness

- [x] 3.1 `loading_progress_system` waits for an empty mesh queue and runs after `MeshSystems`. Tests.

## 4. Docs

- [x] 4.1 Rustdoc, `README.md`, `CHANGELOG.md`, `docs/architecture.md`.

## 5. Verify

- [x] 5.1 Local checks and review; `verify-report.md`.
