# Design

## Configuration

`MiningConfig` gains `reach: f32`, default `INTERACTION_REACH` (6.0).
`mining_input_system` passes it to `raycast` instead of the constant.
Placement is untouched.

## AreaMiningPlugin

```rust
pub struct AreaMiningPlugin { pub size: u32 }
impl AreaMiningPlugin { pub fn new(size: u32) -> Self }

#[derive(Resource)]
pub struct AreaMiningConfig { pub size: u32 }
```

The plugin inserts `AreaMiningConfig { size }`; a game may change or remove
the resource at runtime. It is not generic and not gated on `items`: the
area logic lives in `mining_input_system::<V>`, which reads
`Option<Res<AreaMiningConfig>>`. Category: Gameplay (a rule, like
`MiningPlugin`). No bundle adds it.

Decision: a square side (`u32`) and not a `UVec2` rectangle. A rectangle has
no natural orientation on a top or bottom face (which world axis is
"width"?), and the issue asks for 2×2 and 3×3, both squares. A rectangle can
be added later as another constructor without breaking this one.

Alternative rejected: a separate system in `AreaMiningPlugin` that reacts to
`VoxelBroken`. It would need the face normal and hit point, which
`VoxelBroken` does not carry, and it would also expand breaks made by game
code that calls `tick_mining` itself. Keeping the logic in the adapter keeps
`AreaMiningPlugin` an adapter option, as the issue frames it.

## Square offsets

`area_offsets(size, face_normal, hit_point, voxel_center) -> Vec<IVec3>`
(private) picks the two tangent axes from the face normal, as the old
`quad_offsets` did. Per axis, with `s` the side of the voxel center the hit
point lies on (`+1` / `-1`):

- odd size `n`: offsets `-(n-1)/2 ..= (n-1)/2`;
- even size `n`: offsets `-(n/2 - 1) ..= n/2`, multiplied by `s`.

The zero offset (the primary voxel) is skipped. `size <= 1` returns nothing.
For `n = 2` this reproduces the old quad exactly.

## Breaking extra voxels

`break_voxel` keeps its checks (chunk loaded, solid, tool level) and adds
`hardness_of(voxel) <= 0.0 → skip`. Each break goes through the edit path
(`edit_voxel`, which sends `ChunkModified` for the chunk and its loaded
border neighbours) and sends `VoxelBroken`, as before.

## Detecting the break

`tick_mining` always receives a target, and sets `state.target` to `None`
only when the voxel broke. The adapter now tests `state.target.is_none()`
after the call, without the `was_mining` snapshot, so a voxel that breaks on
its first frame also gets its area.

## Order

No schedule changes: everything happens inside `mining_input_system`, which
stays in `GameplayInputSystems` after `hotbar_to_tool_system`.

## Tests

The tests that copied the adapter's formulas (`compute_effective_break_time`,
`gated_effective_delta` and the tests using them) are replaced by tests that
run `mining_input_system` in an `App`: one voxel by default, 2×2, 3×3, a
neighbor above the tool level (with drops), an unbreakable neighbor, reach
from the configuration, tool speed, and hardness `0.0` on the primary voxel.
