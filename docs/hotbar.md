# Inventory-backed hotbar

The `items` feature enables these APIs, introduced in version 0.10.4.
`HotbarSlotStyle` and `HotbarPickupPulse` were added in 0.13.0.
The fixed 9-slot layout, `PlayerInventory` and `HotbarLayoutPlugin` arrived in
0.15.0.

## Layout: 9 slots and one equipment slot

Every game has a hotbar of `HOTBAR_SLOTS` (9) slots and a player inventory,
`PlayerInventory<I>`, that holds those 9 slots and one equipment slot. Hotbar
slot *i* is inventory hotbar slot *i*. There is no built-in storage: extra
slots are a `ContainerComponent<I>` of the game's own.

Another hotbar size comes only from the opt-in `HotbarLayoutPlugin::new(n)`,
which no bundle adds. It sets `HotbarLayout` and `HotbarState` to `n` slots;
spawn the inventory with `PlayerInventory::with_layout(&layout)` so that both
agree.

The equipment slot is the game's: the framework stores it and never draws or
interprets it. Pickup does not fill it; `set_equipment`, `take_equipment` and
`swap_equipment_with_hotbar(index)` change it. `DeathDropsPlugin` drops it with
the hotbar.

## Registration and order

```rust,no_run
use bevy::prelude::*;
use voxel_framework::prelude::*;

App::new()
    .add_plugins(DefaultPlugins)
    .add_plugins((
        HotbarPlugin,
        HotbarUiPlugin,
        HotbarContentPlugin::<DefaultItem>::new(),
    ))
    .add_systems(Startup, setup);

fn setup(mut commands: Commands, mut icons: ResMut<ItemIconPalette<DefaultItem>>) {
    icons.register_voxel(DefaultItem::RockFragment, DefaultVoxel::Rock);
    icons.register_voxel(DefaultItem::Crystal, DefaultVoxel::SiliconCrystal);

    let mut inventory = PlayerInventory::<DefaultItem>::new();
    inventory.add(DefaultItem::RockFragment, 1);
    inventory.add(DefaultItem::Crystal, 12);
    commands.spawn(inventory);
}
```

Add `HotbarLayoutPlugin` and configure HotbarUiConfig before Startup. Register
colors before the first PostUpdate; a normal Startup system is sufficient.
The palette uses init_resource, so you may also insert a prebuilt palette before
adding the content plugin. Adding the two UI plugins in either order works.
If UiPlugin or VoxelPlugin already supplies HotbarUiPlugin, add only the content
extension. Register one content item type per hotbar. The extension is opt-in;
convenience bundles keep their existing slot/selection-only behavior.

## Explicit material icons

ItemIconPalette<I> is keyed by full item equality, not item or voxel byte ids.
register(item, rgba) installs/replaces an sRGB RGBA color, the same space as VoxelType::color. register_voxel(item,
voxel) samples VoxelType::color() without any type/id correspondence requirement.
For example, DefaultItem::RockFragment (byte 20) can use DefaultVoxel::Rock
(byte 1). No duplicated material constants or automatic mappings are necessary.

color(item) returns Option<[f32; 4]>; remove(item) clears an association. Runtime
palette changes update the UI. Unregistered occupied items show a generic '?'
rather than silently using ItemType::color(). Registered colors render as inset
square UI nodes, leaving the slot background and selection highlight exposed.
Voxel colors are sampled at registration; register again after a palette change.
No textures, images, external assets, or 3D thumbnails are loaded for icons.

## Inventory and updates

The UI reads the single entity with `PlayerInventory<I>`. Each displayed slot
shows the hotbar slot of the same index; empty slots never cause later stacks to
shift visually. An inventory spawned with fewer slots than the layout leaves the
remaining UI slots empty.
Every occupied slot displays its count, including one. Long decimal counts use
a smaller font to fit their slot; stored quantities are unchanged. The selected item name
appears above the row; an empty selected slot displays "Empty hands".
The name, the symbols and the counts use `UiFonts::text` (the engine default
font unless the game inserts `UiFonts`); a change to that resource at runtime
is applied to the spawned text.

Inventory and input changes in Update appear together in PostUpdate, before Bevy
UI preparation. Use Update for game-owned inventory writers; changes made later in
PostUpdate may appear on the following frame. The plugin never mutates inventory or selection. The only
inventory data it keeps is the previous frame's item and quantity per hotbar
slot, used to tell which slot a pickup landed in. Missing/ambiguous containers clear icons, counts,
fallback symbols, and the selected name. A new unique container is read on the
next frame.

## Layout and input

One row is centered at the bottom with 16 logical pixels of bottom/horizontal
margin. The default gap is 4px. Content-mode slots are at most 50px, shrink to
the primary window width (accounting for UiScale), and remain square. The default
UI camera should target the full primary window; custom viewports/multiple UI
targets need game-owned layout. At widths too small even for all gaps, gaps shrink
to avoid overflowing the reserved margin. Legacy HotbarUiConfig field names
and paths remain valid; standalone HotbarUiPlugin still renders only slots and
selection, and retains custom larger preferred slot sizes. Configure the count
before Startup; rebuilding the number of slot entities at runtime is unsupported.

HotbarPlugin retains keys 1-9 (indices 0-8) and wheel navigation through every
slot, including indices 9 and up of a larger `HotbarLayoutPlugin` layout, with
wraparound. `HotbarState::selected()` is always a valid slot. Direct HotbarState::select writes
also update the highlight and label; callers need not emit a UI message.
No inventory capacities, stack limits, cursor capture, storage, or crafting rules
change.

## Borders and empty slots

HotbarUiPlugin initializes a HotbarSlotStyle resource. Its defaults are the
values that used to be hardcoded, so the hotbar looks the same until you insert
your own style. It is read every frame and can be changed at runtime.

```rust,no_run
use bevy::prelude::*;
use voxel_framework::prelude::*;

App::new()
    .add_plugins(DefaultPlugins)
    .insert_resource(HotbarSlotStyle {
        border_width: 1.0,
        selected_border_width: 3.0,
        selected_border_color: [1.0, 1.0, 1.0, 1.0],
        empty_slot_alpha: 0.2,
        ..Default::default()
    })
    .add_plugins((
        HotbarPlugin,
        HotbarUiPlugin,
        HotbarContentPlugin::<DefaultItem>::new(),
    ));
```

| Field                   | Default                | Meaning                                   |
|-------------------------|------------------------|-------------------------------------------|
| `border_width`          | `2.0`                  | Border of unselected slots, logical px    |
| `border_color`          | `[0.6, 0.6, 0.6, 0.6]` | sRGB RGBA                                 |
| `selected_border_width` | `2.0`                  | Border of the selected slot, logical px   |
| `selected_border_color` | `[0.6, 0.6, 0.6, 0.6]` | sRGB RGBA                                 |
| `empty_slot_alpha`      | `1.0`                  | Alpha multiplier for empty slots          |

The style is a separate resource rather than new HotbarUiConfig fields so that
existing `HotbarUiConfig { .. }` literals keep compiling.

Borders are drawn inside the slot and do not change its size. A negative or
non-finite width draws no border, and a border is limited to half of the fitted
slot size. empty_slot_alpha multiplies the alpha of the fill and the border of
empty slots; it is clamped to 0..=1 and a non-finite value fades nothing. Only
HotbarContentPlugin knows what a slot holds: with HotbarUiPlugin alone no slot
is faded. The selected slot is never faded, so the selection stays visible on
an empty slot. With no (or an ambiguous) player inventory every slot is empty.

## Pickup reaction

HotbarContentPlugin<I> initializes a disabled HotbarPickupPulse resource.
Insert your own value to make a slot react when it receives an item:

```rust,no_run
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn configure(mut commands: Commands) {
    commands.insert_resource(HotbarPickupPulse {
        scale: 1.15,
        duration: 0.2,
    });
}
```

When an ItemPickedUp<I> message is read, each hotbar slot that holds that item
and whose quantity grew since the previous frame goes from scale 1 to `scale`
and back over `duration` seconds. If one pickup fills several hotbar slots, all
of them pulse; a pickup that lands in a container slot beyond the hotbar pulses
nothing. A new pickup restarts a running pulse.

The scale is applied through the slot's UiTransform: it is visual only, the row
and its neighbors do not move, and the slot's icon and count scale with it. The
plugin writes that scale only while a pulse runs or ends.

The pulse is disabled unless duration is finite and positive and scale is
finite, positive and not 1; HotbarPickupPulse::is_enabled reports this.
Disabling it at runtime returns pulsing slots to rest. It advances with Bevy's
Time resource. DropsPlugin<V, I> writes ItemPickedUp<I> for you; a game that
writes it itself should do so in Update, in the frame the container changes.
The message has no slot index, so a pickup whose slot did not grow in that
frame (for example because the game removed as much as was added) does not
pulse.

Run the native example (no terrain, external images, or textures):

```sh
cargo run --offline --example hotbar_icons -- 800 600 --verify
cargo run --offline --example hotbar_icons -- 1280 720 --verify
cargo run --offline --example hotbar_icons -- 1920 1080 --verify --fullscreen
```

On a 1920x1080 monitor, --fullscreen avoids window-manager decoration/work-area
limits; it uses the primary monitor's actual size. The optional --verify asserts actual computed slot bounds, square sizes, margins,
gaps, centering, and one-row placement. Keys A and C add rock or clear the selected
slot, respectively. Mouse wheel and keys 1-9 select. This is the only inventory
presentation in the example; no drag/drop or extra inventory screen is provided.
