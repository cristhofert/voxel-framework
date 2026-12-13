# Exploration — game data in registries (#179)

Date: 2026-12-13, `dev` at `59d6cb1`. Decisions already taken by the owner
(2026-12-11, 2026-12-13; recorded in #179 and `CONTRACT.md` section 7):
traits are the engine contract, registries hold game data,
`BlockEngineProperties` becomes a read-only view derived from `VoxelType`,
player health and status effects are rebuilt on `StatSet` /
`ActiveEffectSet` with no built-in regeneration or poison.

## What exists

| Data | Read by the engine today | Registry that exists for it |
|---|---|---|
| Solidity, color, alpha, texture layers, material | `VoxelType` (meshing, collision, render) | `BlockEngineProperties` in `BlockDefinition`, set by hand or `from_voxel`; read by nothing |
| Hardness, mining level | `VoxelType::hardness` / `mining_level` (`tick_mining`, `mining_input_system`, crosshair raycast adapter, world manifest) | none (only free-form block attributes) |
| Tool level and speed | `ItemType::tool_level` / `tool_speed` (`hotbar_to_tool_system` → `ToolStats`, manifest) | none (only item attributes) |
| Drops | `DropTable<I>` keyed by voxel byte (`DropsPlugin` on `VoxelBroken`, manifest) | `BlockDropRegistry<I>` keyed by block id; `apply_to_drop_table` copies it into a `DropTable` on request |
| Voxel placed by an item | none: placement maps slot index → voxel byte (#174) | none |
| Player health | `PlayerHealth` resource (damage, fall damage, death and respawn, mobs, death drops, settings tests, examples) | `StatRegistry` / `StatSet` (resource or component), unused by the engine |
| Status effects | `StatusEffect` trait, `ActiveEffects<E>`, `EffectModifiers` (speed, jump, gravity, mining speed, damage resistance, regen, poison) → `AppliedEffectModifiers`, read by `player_move`, damage, `hotbar_to_tool_system` | `EffectRegistry` / `ActiveEffectSet`, unused by the engine |

## Proposed split

One SDD change per step, each its own pull request; all breaking, so they
target 0.15.0 together:

1. **Block engine view.** `BlockEngineProperties` is always
   `from_voxel(voxel)`: the setter and public fields go, getters stay;
   snapshots unchanged. Small.
2. **Mining data from the registries.** Hardness and mining level move from
   `VoxelType` to `BlockDefinition`; tool level and speed move from
   `ItemType` to `ItemDefinition`. `tick_mining`, the mining adapter, the
   crosshair adapter and the manifest read the registries.
3. **Drops from the registry.** `DropsPlugin` reads `BlockDropRegistry`
   directly; `DropTable` goes (or stays as an internal cache).
4. **Placement places the held item** (this is #174): `ItemDefinition`
   names the voxel an item places; the adapter consumes one item.
5. **Player health as a stat, effects as active effects.** `PlayerHealth`
   splits into the health stat (in a `StatSet`) and respawn data;
   `StatusEffect` / `StatusEffectsPlugin` / `EffectModifiers` go. The player
   reads movement and mining multipliers from a neutral resource the game
   writes from its own effects; regeneration and poison become game code.

## Owner's answers (2026-12-13)

- The split above, in that order; each step is its own SDD change and pull
  request, all released together in 0.15.0. Step 4 closes #174. This file
  lives in the first change (`block-engine-view`); later changes refer to it.
- Step 2: typed fields on the definitions (`BlockDefinition` hardness and
  mining level, `ItemDefinition` tool level and speed), removed from
  `VoxelType` and `ItemType`. A voxel with no block definition has hardness 1
  and mining level 0.
- Step 5: the player's health is a stat in a `StatSet` component on the
  player entity. Its id is configurable in `PlayerConfig` (default
  `"health"`); `PlayerPlugin` registers it when the game has not.
