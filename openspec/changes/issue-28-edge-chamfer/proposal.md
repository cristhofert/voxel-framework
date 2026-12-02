# Optional chamfer on convex exposed edges

Request #28: the greedy mesher emits flat axis-aligned faces only. A game
that keeps cubic terrain wants a flat chamfer on outward edges for a faceted
look, with voxels surrounded by others and coplanar seams left untouched.

Decision by the user (2026-12-02): the chamfer is a visual effect of how
voxels are drawn. Nothing on disk and nothing in gameplay.

Scope:

- `MeshConfig { edge_chamfer: Option<f32> }` resource, initialized by
  `MeshPlugin<V>`; `None` keeps the current meshes.
- The mesher cuts convex edges of solid, opaque voxels at LOD 0.
- `generate_chunk_material_meshes_with_config` and
  `mesh_config_changed_system`.
- `examples/terrain_materials.rs --chamfer <width>`.
- Out of scope: collision, raycast, mining, placement, persistence; chamfers
  at LOD 1; rounded edges; chamfers on concave edges; per-voxel-type widths;
  the fragment and mining-overlay meshes; voxel data of chunks that only
  share an edge or corner with the meshed chunk.

Consumer impact: additive. With the default config the output of the mesher
is the same as before. `chunk_mesh_system` has one more parameter.

Affected modules: `src/mesh/greedy.rs`, `src/mesh/neighbor.rs`,
`src/mesh/systems.rs`, `src/mesh/mod.rs`, `src/prelude.rs`.

Rollback: revert the change, or leave `edge_chamfer` at `None`.
