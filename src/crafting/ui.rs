//! The built-in crafting menu, [`CraftingUiPlugin`]. Only with the `ui`
//! Cargo feature.

use std::marker::PhantomData;

use bevy::prelude::*;

use super::{CraftingRegistry, can_craft, try_craft};
use crate::items::ItemType;
use crate::items::inventory::PlayerInventory;

// ─── UI state ────────────────────────────────────────────────────────────────

/// Runtime state of the crafting menu.
#[derive(Resource, Default)]
pub struct CraftingMenuState {
    /// Whether the crafting menu is currently visible.
    pub visible: bool,
    /// Dirty flag: set to `true` to trigger a full UI rebuild on next frame.
    rebuild: bool,
}

// ─── UI markers ───────────────────────────────────────────────────────────────

/// Marker component on the root crafting menu panel.
#[derive(Component)]
struct CraftingMenuRoot;

/// Marker component on each recipe row in the crafting menu.
///
/// `usize::MAX` is used as a sentinel for header/footer rows that are not
/// interactive recipes.
#[derive(Component)]
struct CraftingRecipeRow {
    recipe_index: usize,
}

// ─── Systems ──────────────────────────────────────────────────────────────────

fn spawn_crafting_menu(mut commands: Commands) {
    commands.spawn((
        CraftingMenuRoot,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(10.0),
            top: Val::Px(60.0),
            width: Val::Px(340.0),
            max_height: Val::Vh(75.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(10.0)),
            row_gap: Val::Px(4.0),
            overflow: Overflow::clip_y(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.04, 0.04, 0.88)),
        Visibility::Hidden,
    ));
}

fn toggle_crafting_menu(input: crate::world::ActionInput, mut state: ResMut<CraftingMenuState>) {
    use crate::world::InputAction;
    if input.just_pressed(InputAction::ToggleCrafting) {
        state.visible = !state.visible;
        if state.visible {
            state.rebuild = true;
        }
    }
    // Pause (Escape) closes the crafting menu if open, without consuming the
    // press: the pause menu handles its own.
    if input.just_pressed(InputAction::Pause) && state.visible {
        state.visible = false;
    }
}

fn sync_crafting_visibility(
    state: Res<CraftingMenuState>,
    mut root_q: Query<&mut Visibility, With<CraftingMenuRoot>>,
) {
    if !state.is_changed() {
        return;
    }
    let Ok(mut vis) = root_q.single_mut() else {
        return;
    };
    *vis = if state.visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
}

fn rebuild_crafting_menu<I: ItemType>(
    mut commands: Commands,
    mut state: ResMut<CraftingMenuState>,
    registry: Res<CraftingRegistry<I>>,
    root_q: Query<Entity, With<CraftingMenuRoot>>,
    row_q: Query<Entity, With<CraftingRecipeRow>>,
) {
    if !state.rebuild {
        return;
    }
    state.rebuild = false;

    // Despawn stale rows.
    for e in row_q.iter() {
        commands.entity(e).despawn();
    }

    let Ok(root) = root_q.single() else {
        return;
    };

    // Header.
    let header = commands
        .spawn((
            CraftingRecipeRow {
                recipe_index: usize::MAX,
            },
            Node {
                padding: UiRect::bottom(Val::Px(6.0)),
                ..default()
            },
            Text::new("-- Crafting (C to close) --"),
            TextFont {
                font_size: 15.0,
                ..default()
            },
            TextColor(Color::WHITE),
        ))
        .id();
    commands.entity(root).add_child(header);

    if registry.recipes.is_empty() {
        let empty = commands
            .spawn((
                CraftingRecipeRow {
                    recipe_index: usize::MAX,
                },
                Text::new("No recipes registered."),
                TextFont {
                    font_size: 13.0,
                    ..default()
                },
                TextColor(Color::srgb(0.55, 0.55, 0.55)),
            ))
            .id();
        commands.entity(root).add_child(empty);
        return;
    }

    // One row per recipe.
    for (i, recipe) in registry.recipes.iter().enumerate() {
        let ing_str = recipe
            .ingredients
            .iter()
            .map(|ing| format!("{} ×{}", ing.item.name(), ing.count))
            .collect::<Vec<_>>()
            .join(", ");
        let out_str = recipe
            .outputs
            .iter()
            .map(|out| format!("{} ×{}", out.item.name(), out.count))
            .collect::<Vec<_>>()
            .join(", ");

        let label = format!("[{}]  {} > {}", recipe.name, ing_str, out_str);

        let row = commands
            .spawn((
                CraftingRecipeRow { recipe_index: i },
                Button,
                Node {
                    padding: UiRect::all(Val::Px(6.0)),
                    width: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.15, 0.15, 0.15, 0.90)),
                Text::new(label),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.70, 0.70, 0.70)),
            ))
            .id();
        commands.entity(root).add_child(row);
    }

    // Footer hint.
    let footer = commands
        .spawn((
            CraftingRecipeRow {
                recipe_index: usize::MAX,
            },
            Node {
                padding: UiRect::top(Val::Px(6.0)),
                ..default()
            },
            Text::new("Green = craftable  |  click to craft"),
            TextFont {
                font_size: 11.0,
                ..default()
            },
            TextColor(Color::srgb(0.45, 0.45, 0.45)),
        ))
        .id();
    commands.entity(root).add_child(footer);
}

fn update_crafting_row_colors<I: ItemType>(
    mut row_q: Query<(
        &CraftingRecipeRow,
        &mut BackgroundColor,
        &mut TextColor,
        &Interaction,
    )>,
    registry: Res<CraftingRegistry<I>>,
    container_query: Query<&PlayerInventory<I>>,
    state: Res<CraftingMenuState>,
) {
    if !state.visible {
        return;
    }
    let Ok(container) = container_query.single() else {
        return;
    };
    for (row, mut bg, mut tc, interaction) in row_q.iter_mut() {
        if row.recipe_index == usize::MAX {
            continue;
        }
        let craftable = can_craft(&registry, container, row.recipe_index);
        let hovered = matches!(interaction, Interaction::Hovered | Interaction::Pressed);

        *bg = match (craftable, hovered) {
            (true, true) => BackgroundColor(Color::srgba(0.18, 0.50, 0.18, 0.95)),
            (true, false) => BackgroundColor(Color::srgba(0.10, 0.28, 0.10, 0.90)),
            (false, true) => BackgroundColor(Color::srgba(0.25, 0.25, 0.25, 0.90)),
            (false, false) => BackgroundColor(Color::srgba(0.15, 0.15, 0.15, 0.90)),
        };
        *tc = if craftable {
            TextColor(Color::srgb(0.82, 1.0, 0.82))
        } else {
            TextColor(Color::srgb(0.45, 0.45, 0.45))
        };
    }
}

fn handle_craft_click<I: ItemType>(
    row_q: Query<(&CraftingRecipeRow, &Interaction), Changed<Interaction>>,
    registry: Res<CraftingRegistry<I>>,
    mut container_query: Query<&mut PlayerInventory<I>>,
    state: Res<CraftingMenuState>,
) {
    if !state.visible {
        return;
    }
    let Ok(mut container) = container_query.single_mut() else {
        return;
    };
    for (row, interaction) in row_q.iter() {
        if row.recipe_index == usize::MAX {
            continue;
        }
        if matches!(interaction, Interaction::Pressed) {
            let _ = try_craft(&registry, &mut *container, row.recipe_index);
        }
    }
}

/// Batteries-included crafting UI plugin.
///
/// Adds [`CraftingMenuState`], spawns the in-game crafting panel, and wires the
/// `C`-key toggle, recipe highlighting, and click-to-craft. Requires
/// [`CraftingPlugin<I>`](super::CraftingPlugin) to have been added first (for the registry).
///
/// # Example
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::crafting::{CraftingPlugin, CraftingUiPlugin, CraftingRecipe, CraftingIngredient};
/// use voxel_framework::items::DefaultItem;
///
/// App::new()
///     .add_plugins(CraftingPlugin::<DefaultItem>::new())
///     .add_plugins(CraftingUiPlugin::<DefaultItem>::new())
///     .add_systems(Startup, register_recipes);
///
/// fn register_recipes(mut registry: ResMut<voxel_framework::crafting::CraftingRegistry<DefaultItem>>) {
///     registry.add(CraftingRecipe {
///         name: "Iron Block",
///         ingredients: vec![CraftingIngredient { item: DefaultItem::IronOre, count: 9 }],
///         outputs:     vec![CraftingIngredient { item: DefaultItem::Coal,  count: 1 }],
///     });
/// }
/// ```
pub struct CraftingUiPlugin<I: ItemType> {
    _m: PhantomData<I>,
}

impl<I: ItemType> CraftingUiPlugin<I> {
    pub fn new() -> Self {
        Self { _m: PhantomData }
    }
}

impl<I: ItemType> Default for CraftingUiPlugin<I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I: ItemType> Plugin for CraftingUiPlugin<I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<CraftingMenuState>();
        app.add_systems(Startup, spawn_crafting_menu);
        app.add_systems(
            Update,
            (
                toggle_crafting_menu,
                sync_crafting_visibility,
                rebuild_crafting_menu::<I>,
                update_crafting_row_colors::<I>,
                handle_craft_click::<I>,
            )
                .chain(),
        );
    }
}
