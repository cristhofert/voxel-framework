//! The item type trait and the built-in item palette.
//!
//! `content` (the item registry) and `items` both name them, so they live
//! below both. They are re-exported at their public paths,
//! `voxel_framework::items` and `voxel_framework::items::inventory`.

use std::hash::Hash;

use crate::voxel::{DefaultVoxel, VoxelType};

// ─── ItemType trait ───────────────────────────────────────────────────────────

/// Contract that all item types must satisfy to participate in the item pipeline.
///
/// Implement this trait for any `Copy + Hash + Default` enum to make it usable
/// with [`Inventory`](crate::items::Inventory), [`crate::items::drops::DropsPlugin`], and
/// [`crate::items::persistence::save_inventory`] /
/// [`crate::items::persistence::load_inventory`].
///
/// The framework ships [`DefaultItem`] as a ready-made implementation.
/// Custom implementations should designate one variant as the *empty sentinel*
/// (returned by [`Default`]) and override [`ItemType::is_empty`] accordingly.
///
/// # Contract
///
/// * `Copy + Clone` — slots are copied freely; no heap allocation per item.
/// * `Default` — produces the empty-sentinel value.
/// * `PartialEq + Eq + Hash` — required for slot deduplication and hash-map
///   lookups in the content registries.
/// * `Send + Sync + 'static` — required for use as a Bevy
///   [`Resource`](bevy::prelude::Resource) type parameter.
/// * [`to_byte`](ItemType::to_byte) / [`from_byte`](ItemType::from_byte) —
///   stable single-byte encoding used by the JSON persistence layer.  Unknown
///   bytes must round-trip to `Self::default()`.
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::items::ItemType;
///
/// #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
/// enum MyItem { #[default] Empty, Wood, Stone }
///
/// impl ItemType for MyItem {
///     fn name(&self) -> &'static str {
///         match self { MyItem::Empty => "Empty", MyItem::Wood => "Wood", MyItem::Stone => "Stone" }
///     }
///     fn color(&self) -> [f32; 4] {
///         match self {
///             MyItem::Empty => [0.0; 4],
///             MyItem::Wood  => [0.55, 0.35, 0.20, 1.0],
///             MyItem::Stone => [0.50, 0.50, 0.50, 1.0],
///         }
///     }
///     fn to_byte(&self) -> u8   { match self { MyItem::Empty => 0, MyItem::Wood => 1, MyItem::Stone => 2 } }
///     fn from_byte(b: u8) -> Self { match b { 1 => MyItem::Wood, 2 => MyItem::Stone, _ => MyItem::Empty } }
///     fn is_empty(&self) -> bool { matches!(self, MyItem::Empty) }
/// }
/// ```
pub trait ItemType: Copy + Clone + Default + Send + Sync + PartialEq + Eq + Hash + 'static {
    /// Human-readable display name for this item (e.g. `"Iron Ore"`).
    ///
    /// Used by UI widgets such as the pickup notification overlay.
    fn name(&self) -> &'static str;

    /// Default RGBA display colour for this item in sRGB, with components in
    /// `[0.0, 1.0]`: the same space as `VoxelType::color`.
    ///
    /// Used by hotbar and inventory UI as a fallback when no sprite is available,
    /// and by the optional [`DropVisualPlugin`](crate::items::DropVisualPlugin) for world drops.
    fn color(&self) -> [f32; 4];

    /// Encodes this item variant as a single byte for JSON persistence.
    ///
    /// The mapping must be stable across game versions; changing it will
    /// corrupt existing save files.  The empty-sentinel variant should map
    /// to `0`.
    fn to_byte(&self) -> u8;

    /// Decodes a single byte back into an item variant.
    ///
    /// Unknown byte values — for example from a future game version — **must**
    /// return `Self::default()` rather than panicking so that save files from
    /// newer versions degrade gracefully.
    fn from_byte(b: u8) -> Self;

    /// Returns `true` if this variant is the empty-slot sentinel.
    ///
    /// The default implementation returns `false`; override it for the variant
    /// that represents "nothing here" (typically the `Default` variant).
    fn is_empty(&self) -> bool {
        false
    }

    /// Largest number of this item one slot holds.
    ///
    /// [`Inventory::add`](crate::items::Inventory::add) fills a stack up to this number and opens another
    /// slot for the rest. Default: `u32::MAX`, which keeps every unit of an
    /// item in one slot. A value below `1` is treated as `1`.
    ///
    /// The limit applies when items are added. A stack that is already larger
    /// (written to the public fields, or loaded from a file saved with a
    /// higher limit) is left as it is and receives nothing more.
    fn max_stack(&self) -> u32 {
        u32::MAX
    }
}

// ─── DefaultItem ─────────────────────────────────────────────────────────────

/// Built-in demo item type: the block items of the default palette, a few
/// materials and three pickaxes.
///
/// `DefaultItem` is the item counterpart of [`crate::voxel::DefaultVoxel`]:
/// it implements [`ItemType`] out of the box. Its definitions and the drops
/// of the terrain blocks ship as [`DefaultItem::item_definitions`] and
/// [`DefaultItem::terrain_block_drops`], which the game registers.
///
/// `Empty` is the empty-slot sentinel returned by [`Default`] and by
/// [`ItemType::from_byte`] for unknown byte values.  It should never appear
/// as a real collectible.
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::items::{DefaultItem, Inventory};
///
/// let mut inv = Inventory::<DefaultItem>::new(9);
/// inv.add(DefaultItem::Cobblestone, 3);
/// ```
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub enum DefaultItem {
    /// Empty slot sentinel — not a real item; returned by [`Default`].
    #[default]
    Empty,
    /// Dirt block; placeable Dirt voxel item (byte 2, matches DefaultVoxel::Dirt).
    Dirt,
    /// Sand block; placeable Sand voxel item (byte 4, matches DefaultVoxel::Sand).
    Sand,
    /// Wood log block; placeable Wood voxel item (byte 5, matches DefaultVoxel::Wood).
    Wood,
    /// Gravel block; placeable Gravel voxel item (byte 7, matches DefaultVoxel::Gravel).
    Gravel,
    /// Snow block; placeable Snow voxel item (byte 8, matches DefaultVoxel::Snow).
    Snow,
    /// Coal ore block; placeable CoalOre voxel item (byte 10, matches DefaultVoxel::CoalOre).
    CoalOre,
    /// Iron ore block; placeable IronOre voxel item (byte 11, matches DefaultVoxel::IronOre).
    IronOre,
    /// Cobblestone block; placeable Cobblestone voxel item (byte 12).
    Cobblestone,
    /// Sandstone block; placeable Sandstone voxel item (byte 13).
    Sandstone,
    /// Wooden planks block; placeable Planks voxel item (byte 14).
    Planks,
    /// Fired clay brick block; placeable Brick voxel item (byte 15).
    Brick,
    /// Coal lump; dropped from CoalOre voxels (byte 16).
    Coal,
    /// Smelted iron ingot; produced from IronOre (byte 17).
    IronIngot,
    /// Wood log; dropped from Wood voxels (byte 18).
    Log,
    /// Snowball; dropped from Snow voxels (byte 19).
    Snowball,
    /// Wooden pickaxe — tool level 1, normal speed. Crafted from wood (byte 23).
    WoodenPickaxe,
    /// Stone pickaxe — tool level 1, 2× speed. Crafted from cobblestone (byte 24).
    StonePickaxe,
    /// Iron pickaxe — tool level 2, 4× speed. Crafted from iron ore (byte 25).
    IronPickaxe,
}

impl ItemType for DefaultItem {
    fn name(&self) -> &'static str {
        match self {
            DefaultItem::Empty => "Empty",
            DefaultItem::Dirt => "Dirt",
            DefaultItem::Sand => "Sand",
            DefaultItem::Wood => "Wood",
            DefaultItem::Gravel => "Gravel",
            DefaultItem::Snow => "Snow",
            DefaultItem::CoalOre => "Coal Ore",
            DefaultItem::IronOre => "Iron Ore",
            DefaultItem::Cobblestone => "Cobblestone",
            DefaultItem::Sandstone => "Sandstone",
            DefaultItem::Planks => "Planks",
            DefaultItem::Brick => "Brick",
            DefaultItem::Coal => "Coal",
            DefaultItem::IronIngot => "Iron Ingot",
            DefaultItem::Log => "Log",
            DefaultItem::Snowball => "Snowball",
            DefaultItem::WoodenPickaxe => "Wooden Pickaxe",
            DefaultItem::StonePickaxe => "Stone Pickaxe",
            DefaultItem::IronPickaxe => "Iron Pickaxe",
        }
    }

    fn color(&self) -> [f32; 4] {
        match self {
            DefaultItem::Empty => [0.0, 0.0, 0.0, 0.0],
            // Block-items: delegate to the matching voxel color for visual consistency.
            DefaultItem::Dirt
            | DefaultItem::Sand
            | DefaultItem::Wood
            | DefaultItem::Gravel
            | DefaultItem::Snow
            | DefaultItem::CoalOre
            | DefaultItem::IronOre
            | DefaultItem::Cobblestone
            | DefaultItem::Sandstone
            | DefaultItem::Planks
            | DefaultItem::Brick => DefaultVoxel::from_byte(self.to_byte()).color(),
            // Processed / dropped items — explicit colors.
            DefaultItem::Coal => [0.15, 0.15, 0.15, 1.0],
            DefaultItem::IronIngot => [0.75, 0.65, 0.55, 1.0],
            DefaultItem::Log => [0.40, 0.28, 0.12, 1.0],
            DefaultItem::Snowball => [0.92, 0.95, 1.00, 1.0],
            // Tools.
            DefaultItem::WoodenPickaxe => [0.55, 0.35, 0.20, 1.0],
            DefaultItem::StonePickaxe => [0.50, 0.50, 0.50, 1.0],
            DefaultItem::IronPickaxe => [0.70, 0.75, 0.80, 1.0],
        }
    }

    fn to_byte(&self) -> u8 {
        match self {
            DefaultItem::Empty => 0,
            // Block-items: bytes match DefaultVoxel::to_byte()
            DefaultItem::Dirt => 2,
            DefaultItem::Sand => 4,
            DefaultItem::Wood => 5,
            DefaultItem::Gravel => 7,
            DefaultItem::Snow => 8,
            DefaultItem::CoalOre => 10,
            DefaultItem::IronOre => 11,
            DefaultItem::Cobblestone => 12,
            DefaultItem::Sandstone => 13,
            DefaultItem::Planks => 14,
            DefaultItem::Brick => 15,
            // Processed / dropped items
            DefaultItem::Coal => 16,
            DefaultItem::IronIngot => 17,
            DefaultItem::Log => 18,
            DefaultItem::Snowball => 19,
            DefaultItem::WoodenPickaxe => 23,
            DefaultItem::StonePickaxe => 24,
            DefaultItem::IronPickaxe => 25,
        }
    }

    fn from_byte(b: u8) -> Self {
        match b {
            // Block-items (bytes 2–15 mirror DefaultVoxel)
            2 => DefaultItem::Dirt,
            4 => DefaultItem::Sand,
            5 => DefaultItem::Wood,
            7 => DefaultItem::Gravel,
            8 => DefaultItem::Snow,
            10 => DefaultItem::CoalOre,
            11 => DefaultItem::IronOre,
            12 => DefaultItem::Cobblestone,
            13 => DefaultItem::Sandstone,
            14 => DefaultItem::Planks,
            15 => DefaultItem::Brick,
            // Processed / dropped items
            16 => DefaultItem::Coal,
            17 => DefaultItem::IronIngot,
            18 => DefaultItem::Log,
            19 => DefaultItem::Snowball,
            23 => DefaultItem::WoodenPickaxe,
            24 => DefaultItem::StonePickaxe,
            25 => DefaultItem::IronPickaxe,
            // Bytes 0, 1, 3, 6, 9, 20–22 (asteroid items until 0.15) and
            // anything else → Empty
            _ => DefaultItem::Empty,
        }
    }

    fn is_empty(&self) -> bool {
        matches!(self, DefaultItem::Empty)
    }
}
