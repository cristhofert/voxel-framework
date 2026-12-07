# Design

## A resource read at the spawn

```
spawn_drops_system ─► spawn_dropped_item ─┐
a system of the game ► spawn_dropped_item ─┼─► spawn(DroppedItem) ─► apply_drop_lifetime
drop_inventory_on_death ───────────────────┘                          │
                                                 DropLifetime exists? ─┤ yes: lifetime = secs
                                                                       └ no: unchanged
```

`spawn_dropped_item` takes `&mut Commands` and nothing else, and games already
call it, so it cannot receive the resource as a parameter. It queues an entity
command, `apply_drop_lifetime::<I>`, right after the spawn. The command runs
with world access when the commands are applied, in the same flush as the
spawn, reads `DropLifetime` if it exists and writes `DroppedItem::lifetime`.
`drop_inventory_on_death` queues the same command after its own spawn, which
keeps the velocity of `DeathDropsConfig`.

Alternatives not taken:

- A system on `Added<DroppedItem<I>>`: it would also rewrite drops the game
  built by hand with their own lifetime, and it would act one schedule point
  later than the spawn.
- Making `DROP_LIFETIME_SECS` configurable through `MagnetConfig` or a field
  on `DeathDropsConfig`: neither struct is `#[non_exhaustive]`, so a field
  cannot be added in 0.13.x.

## Which value wins for death drops

`DeathDropsConfig::lifetime` is a public `f32` with a default of 60. It cannot
become optional in 0.13.x, and its value cannot tell "the game chose 60" from
"the game chose nothing". So the rule is by presence of the new resource:
no plugin inserts `DropLifetime`, and when the game does, it governs every
drop, including death drops. Without it, 0.13.7 behavior is exact.

The cost: with `DropLifetime` present, death drops cannot have their own
duration. `DropLifetime` is `#[non_exhaustive]` with constructors, so a field
for that can be added later without breaking games.

## Values

`secs` is used as given. `f32::INFINITY` never reaches zero in
`magnet_system` (`inf - dt` is `inf`), so `forever()` needs no special case.
Zero or a negative value expires the drop the first time `magnet_system`
runs. The value is not validated: it is game code, not player input.

## System order and generics

No system is added and no order changes. `apply_drop_lifetime` is generic
over `I: ItemType` only to find `DroppedItem<I>`; `DropLifetime` itself is
not generic, so one value serves every item type of the game.
