# Design

## Steps

```json
{ "do": "mouse_button", "button": "left", "action": "press" }
{ "do": "scroll", "y": -1 }
```

`mouse_button` reuses `KeyAction` for `action` (`tap` default, `press`,
`release`), so the two input steps read the same and share the frame rule
already documented for `key`. The button is a small serde enum
(`MouseButtonName`: `left`, `right`, `middle`, `back`, `forward`) instead of a
free string parsed at run time like key names: the set is closed, so an
unknown name is rejected when the script loads (with `deny_unknown_fields`
already in place for the step) instead of failing mid-run.
`MouseButton::Other(u16)` is not exposed: no framework system reads it.

`scroll` takes only `y` in lines. `x` and pixel units are left out: no
framework system reads them, and `hotbar_input_system` converts pixels to
lines itself. They can be added later as optional fields without breaking
scripts.

## Where the input goes

`automation_system` runs in `PreUpdate`, after `InputSystems` and
`UiSystems::Focus`. That placement already makes `key` work: Bevy's own input
systems have cleared `just_pressed` and processed the window events for the
frame, then the plugin presses the key, and `Update` sees it as pressed and
just pressed.

- Mouse buttons: same as keys. `ButtonInput<MouseButton>` is written with
  `press` / `release`; taps are released at the start of the next tick, with a
  second list next to `keys_to_release`.
- Wheel: `MouseWheel` is a message. The plugin writes it with
  `World::write_message` in `PreUpdate`; every `MessageReader<MouseWheel>` in
  `Update` (such as `hotbar_input_system`) reads it in the same frame. Because
  it is written after `InputSystems`, Bevy's `AccumulatedMouseScroll` resource
  does **not** include it. That is documented: a game system that reads
  `AccumulatedMouseScroll` instead of the messages will not see automation
  scrolls. Writing the message before `InputSystems` would need a second
  system in another place in the schedule for one step; not worth it for the
  minimal scope.
- The window of the message is the entity with `PrimaryWindow`. Without one
  the step fails: a headless app has nothing to scroll.

No system order changes: the plugin keeps its single system.

## Generic types

None: the steps are not generic and no new plugin is added.
