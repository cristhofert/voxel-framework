# Design

## One system in the Render set

```
State<PauseMenuState> (optional) ──changed?──► hide_crosshair_in_menus
                                                   │
                     Playing  ─► Visibility::Inherited ─┤ on every root with CrosshairDrawn
                     Paused / Settings ─► Visibility::Hidden ┘
```

`hide_crosshair_in_menus` takes `Option<Res<State<PauseMenuState>>>`, the
same way `player_cursor_system` and `camera_response` read the menu state
without requiring `PauseMenuPlugin`. It returns when the resource is missing
or not changed, so it writes nothing in a game without the pause menu and
nothing in a frame without a transition.

## Order

State transitions run in the `StateTransition` schedule, before `Update`, so
`OnEnter(Paused)` spawns the menu and the same frame's `Update` hides the
crosshair: the menu never appears with the crosshair over it. The system is
added to `CrosshairSystems::Render`, after `update_crosshair`. The order with
`update_crosshair` does not matter for the result: that system rebuilds only
the children of the root, which inherit the root's visibility.

## Why the root's `Visibility`

`Node` requires `Visibility`, so the root has one without the spawn code
naming it, and children default to `Inherited`. Hiding the root hides every
shape. Despawning the crosshair and spawning it again on `Playing` would also
work, but would lose what a game changed on the crosshair entities and repeat
the `CrosshairConfig::visible` check.

## Why only on a change

Writing `Hidden`/`Inherited` every frame would also hide the crosshair
correctly, but would undo a visibility the game sets on the root while
playing. Writing on a change keeps that, at the cost that a game which hides
the crosshair, opens the menu and closes it sees it again; a game that wants
it hidden for good uses `CrosshairConfig::visible` or sets it again after
`OnEnter(Playing)`.
