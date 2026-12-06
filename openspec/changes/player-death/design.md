# Design

## One place that respawns

Death had two code paths because the fall path did the whole job inline and
the damage path delegated half of it to `respawn_system`. The respawn now
lives only in `respawn_system`, driven by `PlayerDied`:

```
player_fall_damage ─┐
health_system ──────┼─► PlayerDied ─► respawn_system ─► PlayerRespawned
a system of the game┘                  │
                                       ├ health = max_health
                                       ├ player Transform = spawn, velocity 0,
                                       │  gravity frozen until terrain loads,
                                       │  immune to the next landing
                                       └ ViewerPosition = spawn
```

`PlayerDied` is the request; a game can send it itself for a cause of death
that is not health (the request: a suit without oxygen). The alternative, a
shared helper called by both death systems, would leave a `PlayerDied` sent by
the game doing nothing but move the viewer, which is the bug of today.

Several `PlayerDied` in one frame are one death: the second one would report
the spawn point as the place of death.

## Fall damage is ordinary damage

`PlayerDamaged` is read by `health_system` as a request and by anything else
as a notification. `player_fall_damage` both applied its damage and sent the
message, so the damage was applied twice. With one respawn path this became
visible: a lethal fall produced two `PlayerDied`, possibly in different
frames, and the second respawn reported the spawn point as the place of
death. The fall system now only sends the message. Removing the message
instead would take away the notification a game uses for a sound or a flash.

## Why a new message and not fields on `PlayerDied`

`PlayerDied` is a public unit struct. Adding a field breaks every
`writer.write(PlayerDied)` and every pattern on it, and the 0.13 line ships
additive changes. `PlayerRespawned` carries the data and also says something
`PlayerDied` cannot: the respawn already happened, so a reader sees the player
at the spawn point and can refill what the game owns.

`PlayerRespawned` is `#[non_exhaustive]`: fields can be added later (a cause,
an entity) without a break. A game reads it; only the framework builds it.

## The spawn point

`PlayerHealth::spawn_position` is documented as the respawn point a game can
move at runtime, and it is the value saved on exit. `respawn_system` used
`PlayerConfig::spawn_position` for the viewer. It now uses the first one, and
falls back to the second, then to the origin, when a resource is absent, so
the system still works in an app composed by hand.

For the same reason the system takes `ViewerPosition`, `PlayerHealth` and the
`PlayerRespawned` messages as optional parameters and does what it can
without them.

## System order

`health_system` runs after `player_fall_damage`, and `respawn_system` after
`health_system`, so a death is resolved in the frame it happens, and before `player_sync_viewer`.
It is not gated by pause, like `health_system`: damage can kill while a menu
is open. Without the explicit order a death would still be handled, one frame
late, because messages live two frames.

## Ordinary drops

`spawn_dropped_item(commands, item, count, position)` spawns
`DroppedItem::new(item, count)` with a `Transform`. `DroppedItem::new` uses
`DROP_SPAWN_VELOCITY` and `DROP_LIFETIME_SECS`. `spawn_drops_system` calls the
same function, so "ordinary" has one definition. Everything after the spawn
(visuals from `DropVisualPlugin`, the magnet, pickup, expiry) is keyed on the
`DroppedItem` component and needs no change.

A request message was considered and left out: spawning a component is the
normal way to do this in Bevy, and the fields of `DroppedItem` are public.

## What the player leaves behind

`DeathDropsPlugin<I>` is in `items`, because it needs the item type, and is
opt-in, because losing the inventory is a rule of the game. It reads
`PlayerRespawned`, so the player, which carries `ItemCollector`, is already at
the spawn point when the drops appear and does not collect them back at once.
A player that dies within pickup range of its spawn point does; that is
accepted and documented.

One drop per occupied slot, with the count of the slot, at `died_at`. The
slots are emptied in place, so the capacity and the hotbar selection stay.

`DeathDropsConfig { lifetime, velocity }` defaults to the ordinary values.
It exists because an ordinary drop lasts 60 seconds and moves up at 2 units
per second while a collector exists, and a game where the way back takes
longer needs to change that without writing its own system.

The plugin adds its system `.after(respawn_system)` only as an ordering hint;
it works in any order because the position is in the message.
