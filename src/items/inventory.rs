//! Slot-based inventory resource and the [`ItemType`] trait.
//!
//! This module is the data layer of the item system.  It defines the
//! [`ItemType`] trait that all item enums must implement, the [`Inventory`]
//! resource that stores collected items, and the [`ItemPickedUp`] message
//! emitted whenever items successfully enter the inventory.
//!
//! The design mirrors [`crate::voxel::VoxelType`]: item types are lightweight
//! value types (typically unit-variant enums) stored densely in a flat slot
//! vector.  The actual spawning, attraction, and pickup logic lives in
//! [`crate::items::drops`]; this module is concerned only with the data model.

use std::hash::Hash;

use crate::voxel::{DefaultTerrainVoxel, VoxelType};
use bevy::prelude::*;

// ─── Container trait ─────────────────────────────────────────────────────────

/// Neutral failure reasons for an atomic container exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContainerExchangeError {
    /// A positive sentinel quantity or an overflowing quantity list.
    InvalidRequest,
    /// The container's shape, live stacks, or totals are invalid.
    InvalidContainer,
    /// The container cannot supply every requested item.
    InsufficientItems,
    /// The post-consumption outputs exceed slot or numeric capacity.
    CapacityExceeded,
}

/// Normalize by item equality, retaining first-occurrence order (not byte identity).
pub(crate) fn normalize_quantities<I: ItemType>(
    quantities: &[(I, u32)],
) -> Result<Vec<(I, u32)>, ContainerExchangeError> {
    let mut normalized: Vec<(I, u32)> = Vec::new();
    for &(item, count) in quantities {
        if count == 0 {
            continue;
        }
        if item == I::default() || item.is_empty() {
            return Err(ContainerExchangeError::InvalidRequest);
        }
        if let Some((_, total)) = normalized
            .iter_mut()
            .find(|(existing, _)| *existing == item)
        {
            *total = total
                .checked_add(count)
                .ok_or(ContainerExchangeError::InvalidRequest)?;
        } else {
            normalized.push((item, count));
        }
    }
    Ok(normalized)
}

/// Abstraction over slot-based item storage.
///
/// Any type that holds items in indexed slots can implement this trait to be
/// usable with the framework's pickup, hotbar, and crafting systems.
///
/// The framework provides three built-in implementors:
/// - [`Inventory<I>`] — the plain slot storage.
/// - [`ContainerComponent<I>`] — a component for containers of the game's own.
/// - [`PlayerInventory<I>`] — the player inventory, over its hotbar slots.
pub trait Container<I: ItemType> {
    /// Adds `count` of `item`.  Returns the number of items that could NOT be
    /// inserted due to capacity (0 = all inserted).
    fn add(&mut self, item: I, count: u32) -> u32;

    /// Removes up to `count` of `item`.  Returns the number actually removed.
    fn remove(&mut self, item: I, count: u32) -> u32;

    /// Total number of `item` across all slots.
    fn count_of(&self, item: I) -> u32;

    /// Maximum number of distinct item stacks this container can hold.
    fn capacity(&self) -> usize;

    /// Returns `true` if every slot is occupied.
    fn is_full(&self) -> bool;

    /// Iterates over all slots, yielding `Some(&InventorySlot<I>)` for occupied
    /// slots and `None` for empty ones.  Yields exactly `capacity()` items.
    fn iter_slots(&self) -> impl Iterator<Item = Option<&InventorySlot<I>>>;

    /// Returns the slot at `index`, or `None` if the index is out of bounds or
    /// the slot is empty.  Never panics.
    fn slot_at(&self, index: usize) -> Option<&InventorySlot<I>>;

    /// Optionally consume and produce a complete exchange atomically.
    ///
    /// `None` means unsupported; `None` and `Some(Err(_))` MUST leave the
    /// container unchanged. `Some(Ok(()))` means every quantity was exchanged.
    /// Normalize duplicates by equality in first-occurrence order, ignore zero
    /// quantities, allow empty lists, and reject positive default/empty sentinels
    /// and checked `u32` sums that overflow. Evaluate capacity after consumption.
    /// The default keeps existing implementors compatible; legacy crafting may
    /// partially mutate when their individual operations fail.
    fn try_exchange_atomic(
        &mut self,
        _remove: &[(I, u32)],
        _add: &[(I, u32)],
    ) -> Option<Result<(), ContainerExchangeError>> {
        None
    }
}

// ─── ItemType trait ───────────────────────────────────────────────────────────

/// Contract that all item types must satisfy to participate in the item pipeline.
///
/// Implement this trait for any `Copy + Hash + Default` enum to make it usable
/// with [`Inventory`], [`crate::items::drops::DropsPlugin`], and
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
/// * `Send + Sync + 'static` — required for use as a Bevy [`Resource`] type
///   parameter.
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
    /// and by the optional [`super::DropVisualPlugin`] for world drops.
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
    /// [`Inventory::add`] fills a stack up to this number and opens another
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

// ─── InventorySlot ────────────────────────────────────────────────────────────

/// A single occupied inventory slot, holding a stack of one item type.
///
/// Slots are always non-empty — "no item" is represented by `None` in
/// [`Inventory::slots`] rather than a zero-count `InventorySlot`.
/// The `count` field is therefore always `>= 1` in practice; the drop systems
/// never produce a zero-count slot.
#[derive(Debug, Clone, PartialEq)]
pub struct InventorySlot<I: ItemType> {
    /// The item type stored in this slot.
    pub item: I,
    /// Number of items in the stack.  Always `>= 1` for a live slot.
    pub count: u32,
}

// ─── Inventory ────────────────────────────────────────────────────────────────

/// Why a slot write was refused. Nothing changes when one is returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InventorySlotError {
    /// The index is not a slot of the inventory.
    OutOfRange,
    /// The stack has a zero count or a default/[`ItemType::is_empty`] item,
    /// or it would take the total of its item above `u32::MAX`.
    InvalidStack,
}

/// Fixed-capacity slot storage backed by a flat slot vector.
///
/// The inventory holds up to [`Inventory::capacity`] stacks, each stored as
/// `Option<`[`InventorySlot`]`<I>>`.  `None` denotes an empty slot. The
/// capacity is set at construction and never changes; the fields are private
/// and every write is checked, so a live slot always holds a valid stack.
///
/// Items of the same type are automatically stacked: [`Inventory::add`]
/// fills existing stacks of the matching type, up to
/// [`ItemType::max_stack`], before opening a new slot.
/// [`Inventory::remove`] drains stacks in order and clears slots that reach
/// zero.
///
/// The player inventory is a [`PlayerInventory`], which holds the hotbar
/// slots in an `Inventory`. A container of the game's own, such as a chest or
/// extra storage, is a [`ContainerComponent`] of any capacity.
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::items::{Inventory, DefaultItem};
///
/// let mut inv = Inventory::<DefaultItem>::new(9);
/// inv.add(DefaultItem::IronOre, 5);
/// assert_eq!(inv.count_of(DefaultItem::IronOre), 5);
/// ```
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Inventory<I: ItemType> {
    slots: Vec<Option<InventorySlot<I>>>,
}

impl<I: ItemType> Inventory<I> {
    /// Defensive check before transactional use or persistence.
    pub(crate) fn validate_integrity(&self) -> Result<(), ContainerExchangeError> {
        let quantities: Vec<_> = self
            .slots
            .iter()
            .flatten()
            .map(|slot| (slot.item, slot.count))
            .collect();
        if quantities.iter().any(|(_, count)| *count == 0) {
            return Err(ContainerExchangeError::InvalidContainer);
        }
        normalize_quantities(&quantities)
            .map(|_| ())
            .map_err(|_| ContainerExchangeError::InvalidContainer)
    }

    /// Builds an inventory from decoded slots, then checks it.
    pub(crate) fn from_slots(
        slots: Vec<Option<InventorySlot<I>>>,
    ) -> Result<Self, ContainerExchangeError> {
        let inventory = Self { slots };
        inventory.validate_integrity()?;
        Ok(inventory)
    }

    fn exchange_atomic(
        &mut self,
        remove: &[(I, u32)],
        add: &[(I, u32)],
    ) -> Result<(), ContainerExchangeError> {
        let remove = normalize_quantities(remove)?;
        let add = normalize_quantities(add)?;
        self.validate_integrity()?;
        if remove
            .iter()
            .any(|&(item, count)| self.count_of(item) < count)
        {
            return Err(ContainerExchangeError::InsufficientItems);
        }
        // Copy only private staging data: no extra Clone bound on item/container.
        let mut staged = Self {
            slots: self.slots.clone(),
        };
        for (item, count) in remove {
            if staged.remove(item, count) != count {
                return Err(ContainerExchangeError::InsufficientItems);
            }
        }
        for (item, count) in add {
            if staged.add(item, count) != 0 {
                return Err(ContainerExchangeError::CapacityExceeded);
            }
        }
        self.slots = staged.slots;
        Ok(())
    }

    /// Creates a new empty inventory with the given slot capacity.
    pub fn new(capacity: usize) -> Self {
        Self {
            slots: vec![None; capacity],
        }
    }

    /// Number of slots. Fixed at construction.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// All slots in order, `None` for an empty one. Its length is
    /// [`Self::capacity`].
    pub fn slots(&self) -> &[Option<InventorySlot<I>>] {
        &self.slots
    }

    /// The stack in slot `index`, or `None` when it is empty or out of range.
    pub fn slot(&self, index: usize) -> Option<&InventorySlot<I>> {
        self.slots.get(index).and_then(Option::as_ref)
    }

    /// Puts `stack` in slot `index` (`None` empties it) and returns what the
    /// slot held.
    ///
    /// # Errors
    ///
    /// [`InventorySlotError::OutOfRange`] for an index past the last slot;
    /// [`InventorySlotError::InvalidStack`] for a zero count, a default or
    /// empty item, or a total of the item above `u32::MAX`. Nothing changes
    /// on an error.
    pub fn set_slot(
        &mut self,
        index: usize,
        stack: Option<InventorySlot<I>>,
    ) -> Result<Option<InventorySlot<I>>, InventorySlotError> {
        if index >= self.slots.len() {
            return Err(InventorySlotError::OutOfRange);
        }
        if let Some(stack) = &stack {
            if !is_valid_stack(stack) {
                return Err(InventorySlotError::InvalidStack);
            }
            let others = self
                .slots
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .filter_map(|(_, slot)| slot.as_ref())
                .filter(|slot| slot.item == stack.item)
                .try_fold(0u32, |total, slot| total.checked_add(slot.count));
            if others
                .and_then(|total| total.checked_add(stack.count))
                .is_none()
            {
                return Err(InventorySlotError::InvalidStack);
            }
        }
        Ok(std::mem::replace(&mut self.slots[index], stack))
    }

    /// Empties slot `index` and returns its stack, if any.
    pub fn take_slot(&mut self, index: usize) -> Option<InventorySlot<I>> {
        self.slots.get_mut(index).and_then(Option::take)
    }

    /// Removes up to `count` items from slot `index` only, clearing it at
    /// zero. Returns how many were removed (0 for an empty or missing slot).
    pub fn remove_from_slot(&mut self, index: usize, count: u32) -> u32 {
        let Some(slot) = self.slots.get_mut(index) else {
            return 0;
        };
        let Some(stack) = slot else {
            return 0;
        };
        let take = stack.count.min(count);
        stack.count -= take;
        if stack.count == 0 {
            *slot = None;
        }
        take
    }

    /// Adds `count` of `item` to the inventory.
    ///
    /// Stacks of the same item are filled first, each up to
    /// [`ItemType::max_stack`], then empty slots are opened for the rest, each
    /// also up to that limit. Returns the number of items that could **not**
    /// be added: what is left once no stack has room and no slot is empty, or
    /// what would take the total of the item above the `u32` ceiling.
    ///
    /// A stack already above the limit is not reduced and receives nothing.
    /// Positive default/empty sentinels are rejected without mutation.
    pub fn add(&mut self, item: I, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        if item == I::default() || item.is_empty() || self.validate_integrity().is_err() {
            return count;
        }
        let max_stack = item.max_stack().max(1);
        let accepted = count.min(u32::MAX - self.count_of(item));
        let mut remaining = accepted;

        // First pass: top up existing stacks that have room.
        for slot in self.slots.iter_mut().flatten() {
            if remaining == 0 {
                break;
            }
            if slot.item == item {
                let take = remaining.min(max_stack.saturating_sub(slot.count));
                slot.count += take;
                remaining -= take;
            }
        }

        // Second pass: open new slots for what is left.
        for slot in self.slots.iter_mut() {
            if remaining == 0 {
                break;
            }
            if slot.is_none() {
                let take = remaining.min(max_stack);
                *slot = Some(InventorySlot { item, count: take });
                remaining -= take;
            }
        }

        (count - accepted) + remaining
    }

    /// Removes up to `count` of `item` from the inventory.
    ///
    /// Returns the number of items that were actually removed (may be less than
    /// `count` if the inventory held fewer).
    pub fn remove(&mut self, item: I, count: u32) -> u32 {
        let mut to_remove = count;
        let mut removed = 0u32;

        for slot in self.slots.iter_mut() {
            if to_remove == 0 {
                break;
            }
            if let Some(s) = slot
                && s.item == item
            {
                let take = s.count.min(to_remove);
                s.count -= take;
                to_remove -= take;
                removed += take;
                if s.count == 0 {
                    *slot = None;
                }
            }
        }

        removed
    }

    /// Returns the total number of `item`, saturating at `u32::MAX`.
    pub fn count_of(&self, item: I) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .fold(0u32, |total, slot| total.saturating_add(slot.count))
    }

    /// Returns `true` if every slot is occupied.
    pub fn is_full(&self) -> bool {
        self.slots.iter().all(|s| s.is_some())
    }

    #[cfg(test)]
    pub(crate) fn slots_mut_for_test(&mut self) -> &mut Vec<Option<InventorySlot<I>>> {
        &mut self.slots
    }
}

fn is_valid_stack<I: ItemType>(stack: &InventorySlot<I>) -> bool {
    stack.count > 0 && stack.item != I::default() && !stack.item.is_empty()
}

impl<I: ItemType> Default for Inventory<I> {
    /// Creates a default inventory with 36 slots (4 rows × 9 columns).
    fn default() -> Self {
        Self::new(36)
    }
}

// ─── Container impl for Inventory ────────────────────────────────────────────

impl<I: ItemType> Container<I> for Inventory<I> {
    fn try_exchange_atomic(
        &mut self,
        remove: &[(I, u32)],
        add: &[(I, u32)],
    ) -> Option<Result<(), ContainerExchangeError>> {
        Some(self.exchange_atomic(remove, add))
    }

    fn add(&mut self, item: I, count: u32) -> u32 {
        Inventory::add(self, item, count)
    }

    fn remove(&mut self, item: I, count: u32) -> u32 {
        Inventory::remove(self, item, count)
    }

    fn count_of(&self, item: I) -> u32 {
        Inventory::count_of(self, item)
    }

    fn capacity(&self) -> usize {
        Inventory::capacity(self)
    }

    fn is_full(&self) -> bool {
        Inventory::is_full(self)
    }

    fn iter_slots(&self) -> impl Iterator<Item = Option<&InventorySlot<I>>> {
        self.slots.iter().map(Option::as_ref)
    }

    fn slot_at(&self, index: usize) -> Option<&InventorySlot<I>> {
        self.slot(index)
    }
}

// ─── ContainerComponent ───────────────────────────────────────────────────────

/// Bevy [`Component`] newtype that wraps an [`Inventory<I>`]: a general
/// container of the game's own, such as a chest or extra storage.
///
/// The framework's systems never read it; the player inventory is a
/// [`PlayerInventory`].
///
/// # Examples
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::items::{ContainerComponent, DefaultItem};
///
/// fn spawn_chest(mut commands: Commands) {
///     commands.spawn(ContainerComponent::<DefaultItem>::new(27));
/// }
/// ```
#[derive(Component)]
pub struct ContainerComponent<I: ItemType>(pub Inventory<I>);

impl<I: ItemType> ContainerComponent<I> {
    /// Creates a new `ContainerComponent` wrapping a fresh [`Inventory`] with
    /// the given `capacity`.
    pub fn new(capacity: usize) -> Self {
        Self(Inventory::new(capacity))
    }
}

impl<I: ItemType> Container<I> for ContainerComponent<I> {
    fn try_exchange_atomic(
        &mut self,
        remove: &[(I, u32)],
        add: &[(I, u32)],
    ) -> Option<Result<(), ContainerExchangeError>> {
        Container::try_exchange_atomic(&mut self.0, remove, add)
    }

    fn add(&mut self, item: I, count: u32) -> u32 {
        self.0.add(item, count)
    }

    fn remove(&mut self, item: I, count: u32) -> u32 {
        self.0.remove(item, count)
    }

    fn count_of(&self, item: I) -> u32 {
        self.0.count_of(item)
    }

    fn capacity(&self) -> usize {
        self.0.capacity()
    }

    fn is_full(&self) -> bool {
        self.0.is_full()
    }

    fn iter_slots(&self) -> impl Iterator<Item = Option<&InventorySlot<I>>> {
        self.0.slots.iter().map(Option::as_ref)
    }

    fn slot_at(&self, index: usize) -> Option<&InventorySlot<I>> {
        self.0.slot(index)
    }
}

// ─── PlayerInventory ─────────────────────────────────────────────────────────

/// The player inventory: the hotbar slots and one equipment slot.
///
/// It has [`HOTBAR_SLOTS`](crate::items::HOTBAR_SLOTS) hotbar slots, or the
/// size of [`HotbarLayoutPlugin`](crate::items::HotbarLayoutPlugin) when it is
/// built with [`Self::with_layout`], and the number never changes. Hotbar slot
/// *i* is the slot [`HotbarState`](crate::items::HotbarState) selects as *i*.
///
/// The framework's systems (pickup, tool stats, placement, crafting, death
/// drops, hotbar content) read the one entity that has this component; with
/// none or several they do nothing.
///
/// [`Self::add`], [`Self::remove`], [`Self::count_of`], [`Self::is_full`] and
/// the [`Container`] implementation work on the hotbar only. The equipment
/// slot changes only through the equipment methods: pickup never fills it and
/// crafting never reads it. The framework does not interpret or draw it; it is
/// the game's to use.
///
/// The framework has no built-in storage: extra slots are a
/// [`ContainerComponent`] of the game's own.
///
/// # Examples
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::items::{DefaultItem, PlayerInventory};
///
/// fn spawn_inventory(mut commands: Commands) {
///     commands.spawn(PlayerInventory::<DefaultItem>::new());
/// }
/// ```
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PlayerInventory<I: ItemType> {
    hotbar: Inventory<I>,
    equipment: Option<InventorySlot<I>>,
}

impl<I: ItemType> PlayerInventory<I> {
    /// An empty inventory of [`HOTBAR_SLOTS`](crate::items::HOTBAR_SLOTS)
    /// hotbar slots.
    pub fn new() -> Self {
        Self::with_layout(&crate::items::HotbarLayout::default())
    }

    /// An empty inventory with the hotbar size of `layout`.
    pub fn with_layout(layout: &crate::items::HotbarLayout) -> Self {
        Self {
            hotbar: Inventory::new(layout.hotbar_slots()),
            equipment: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_hotbar_slots(hotbar_slots: usize) -> Self {
        Self::with_layout(&crate::items::HotbarLayout::with_hotbar_slots(hotbar_slots))
    }

    pub(crate) fn from_parts(hotbar: Inventory<I>, equipment: Option<InventorySlot<I>>) -> Self {
        Self { hotbar, equipment }
    }

    /// The hotbar slots, for reading.
    pub fn hotbar(&self) -> &Inventory<I> {
        &self.hotbar
    }

    /// The stack in hotbar slot `index`, or `None`.
    pub fn hotbar_slot(&self, index: usize) -> Option<&InventorySlot<I>> {
        self.hotbar.slot(index)
    }

    /// Puts `stack` in hotbar slot `index`; see [`Inventory::set_slot`].
    pub fn set_hotbar_slot(
        &mut self,
        index: usize,
        stack: Option<InventorySlot<I>>,
    ) -> Result<Option<InventorySlot<I>>, InventorySlotError> {
        self.hotbar.set_slot(index, stack)
    }

    /// Empties hotbar slot `index` and returns its stack.
    pub fn take_hotbar_slot(&mut self, index: usize) -> Option<InventorySlot<I>> {
        self.hotbar.take_slot(index)
    }

    /// Removes up to `count` from hotbar slot `index` only; see
    /// [`Inventory::remove_from_slot`].
    pub fn remove_from_hotbar_slot(&mut self, index: usize, count: u32) -> u32 {
        self.hotbar.remove_from_slot(index, count)
    }

    /// Adds to the hotbar; see [`Inventory::add`]. Returns what did not fit.
    pub fn add(&mut self, item: I, count: u32) -> u32 {
        self.hotbar.add(item, count)
    }

    /// Removes from the hotbar; see [`Inventory::remove`].
    pub fn remove(&mut self, item: I, count: u32) -> u32 {
        self.hotbar.remove(item, count)
    }

    /// Total of `item` in the hotbar.
    pub fn count_of(&self, item: I) -> u32 {
        self.hotbar.count_of(item)
    }

    /// Whether every hotbar slot is occupied.
    pub fn is_full(&self) -> bool {
        self.hotbar.is_full()
    }

    /// The stack in the equipment slot, or `None`.
    pub fn equipment(&self) -> Option<&InventorySlot<I>> {
        self.equipment.as_ref()
    }

    /// Puts `stack` in the equipment slot (`None` empties it) and returns what
    /// it held.
    ///
    /// # Errors
    ///
    /// [`InventorySlotError::InvalidStack`] for a zero count or a default or
    /// empty item; nothing changes.
    pub fn set_equipment(
        &mut self,
        stack: Option<InventorySlot<I>>,
    ) -> Result<Option<InventorySlot<I>>, InventorySlotError> {
        if stack.as_ref().is_some_and(|stack| !is_valid_stack(stack)) {
            return Err(InventorySlotError::InvalidStack);
        }
        Ok(std::mem::replace(&mut self.equipment, stack))
    }

    /// Empties the equipment slot and returns its stack.
    pub fn take_equipment(&mut self) -> Option<InventorySlot<I>> {
        self.equipment.take()
    }

    /// Trades the stacks of hotbar slot `index` and the equipment slot; an
    /// empty side moves the other stack. No item is created or lost.
    ///
    /// # Errors
    ///
    /// [`InventorySlotError::OutOfRange`] for an index past the last hotbar
    /// slot; nothing changes.
    pub fn swap_equipment_with_hotbar(&mut self, index: usize) -> Result<(), InventorySlotError> {
        let slot = self
            .hotbar
            .slots
            .get_mut(index)
            .ok_or(InventorySlotError::OutOfRange)?;
        std::mem::swap(slot, &mut self.equipment);
        Ok(())
    }

    /// Empties the hotbar and the equipment slot, returning every stack.
    pub(crate) fn take_all(&mut self) -> Vec<InventorySlot<I>> {
        let mut stacks: Vec<_> = self
            .hotbar
            .slots
            .iter_mut()
            .filter_map(Option::take)
            .collect();
        stacks.extend(self.equipment.take());
        stacks
    }
}

impl<I: ItemType> Default for PlayerInventory<I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I: ItemType> Container<I> for PlayerInventory<I> {
    fn try_exchange_atomic(
        &mut self,
        remove: &[(I, u32)],
        add: &[(I, u32)],
    ) -> Option<Result<(), ContainerExchangeError>> {
        Some(self.hotbar.exchange_atomic(remove, add))
    }

    fn add(&mut self, item: I, count: u32) -> u32 {
        self.hotbar.add(item, count)
    }

    fn remove(&mut self, item: I, count: u32) -> u32 {
        self.hotbar.remove(item, count)
    }

    fn count_of(&self, item: I) -> u32 {
        self.hotbar.count_of(item)
    }

    fn capacity(&self) -> usize {
        self.hotbar.capacity()
    }

    fn is_full(&self) -> bool {
        self.hotbar.is_full()
    }

    fn iter_slots(&self) -> impl Iterator<Item = Option<&InventorySlot<I>>> {
        self.hotbar.slots.iter().map(Option::as_ref)
    }

    fn slot_at(&self, index: usize) -> Option<&InventorySlot<I>> {
        self.hotbar.slot(index)
    }
}

// ─── Messages ────────────────────────────────────────────────────────────────

/// Message emitted when one or more items are successfully added to the inventory.
///
/// The magnet system in [`crate::items::drops`] writes this message after
/// adding items to [`Inventory`].  UI systems — such as the pickup notification
/// overlay — subscribe to this message to display transient feedback.
///
/// Note: this message is only written when at least one item was actually
/// inserted (i.e. `count > 0`).  If the inventory was full the message is
/// **not** written even though a pickup was attempted.
#[derive(Message, Debug, Clone)]
pub struct ItemPickedUp<I: ItemType> {
    /// The item type that was picked up.
    pub item: I,
    /// Number of items that were successfully inserted.  Always `>= 1`.
    pub count: u32,
}

// ─── DefaultItem ─────────────────────────────────────────────────────────────

/// Built-in item type covering common mineral pickups.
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
/// inv.add(DefaultItem::Crystal, 3);
/// ```
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub enum DefaultItem {
    /// Empty slot sentinel — not a real item; returned by [`Default`].
    #[default]
    Empty,
    /// Dirt block; placeable Dirt voxel item (byte 2, matches DefaultTerrainVoxel::Dirt).
    Dirt,
    /// Sand block; placeable Sand voxel item (byte 4, matches DefaultTerrainVoxel::Sand).
    Sand,
    /// Wood log block; placeable Wood voxel item (byte 5, matches DefaultTerrainVoxel::Wood).
    Wood,
    /// Gravel block; placeable Gravel voxel item (byte 7, matches DefaultTerrainVoxel::Gravel).
    Gravel,
    /// Snow block; placeable Snow voxel item (byte 8, matches DefaultTerrainVoxel::Snow).
    Snow,
    /// Coal ore block; placeable CoalOre voxel item (byte 10, matches DefaultTerrainVoxel::CoalOre).
    CoalOre,
    /// Iron ore block; placeable IronOre voxel item (byte 11, matches DefaultTerrainVoxel::IronOre).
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
    /// Fragment of common rock; drops from Stone voxels (byte 20).
    RockFragment,
    /// Silicon crystal shard; drops from crystal voxels (byte 21).
    Crystal,
    /// Rare mineral node; drops from high-value voxels (byte 22).
    RareMineral,
    /// Wooden pickaxe — tool level 1, normal speed. Crafted from wood (byte 23).
    WoodenPickaxe,
    /// Stone pickaxe — tool level 1, 2× speed. Crafted from rock fragments (byte 24).
    StonePickaxe,
    /// Iron pickaxe — tool level 2, 4× speed. Crafted from iron ore (byte 25).
    IronPickaxe,
    /// Deprecated alias for IronOre block — maps to byte 11 on write, never returned by from_byte.
    IronOreItem,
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
            DefaultItem::IronOreItem => "Iron Ore",
            DefaultItem::Cobblestone => "Cobblestone",
            DefaultItem::Sandstone => "Sandstone",
            DefaultItem::Planks => "Planks",
            DefaultItem::Brick => "Brick",
            DefaultItem::Coal => "Coal",
            DefaultItem::IronIngot => "Iron Ingot",
            DefaultItem::Log => "Log",
            DefaultItem::Snowball => "Snowball",
            DefaultItem::RockFragment => "Rock Fragment",
            DefaultItem::Crystal => "Crystal",
            DefaultItem::RareMineral => "Rare Mineral",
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
            | DefaultItem::IronOreItem
            | DefaultItem::Cobblestone
            | DefaultItem::Sandstone
            | DefaultItem::Planks
            | DefaultItem::Brick => DefaultTerrainVoxel::from_byte(self.to_byte()).color(),
            // Processed / dropped items — explicit colors.
            DefaultItem::Coal => [0.15, 0.15, 0.15, 1.0],
            DefaultItem::IronIngot => [0.75, 0.65, 0.55, 1.0],
            DefaultItem::Log => [0.40, 0.28, 0.12, 1.0],
            DefaultItem::Snowball => [0.92, 0.95, 1.00, 1.0],
            DefaultItem::RockFragment => [0.35, 0.30, 0.28, 1.0],
            DefaultItem::Crystal => [0.40, 0.50, 0.80, 1.0],
            DefaultItem::RareMineral => [0.20, 0.85, 0.60, 1.0],
            // Tools.
            DefaultItem::WoodenPickaxe => [0.55, 0.35, 0.20, 1.0],
            DefaultItem::StonePickaxe => [0.50, 0.50, 0.50, 1.0],
            DefaultItem::IronPickaxe => [0.70, 0.75, 0.80, 1.0],
        }
    }

    fn to_byte(&self) -> u8 {
        match self {
            DefaultItem::Empty => 0,
            // Block-items: bytes match DefaultTerrainVoxel::to_byte()
            DefaultItem::Dirt => 2,
            DefaultItem::Sand => 4,
            DefaultItem::Wood => 5,
            DefaultItem::Gravel => 7,
            DefaultItem::Snow => 8,
            DefaultItem::CoalOre => 10,
            DefaultItem::IronOre => 11,
            DefaultItem::IronOreItem => 11, // deprecated alias; collapses to IronOre byte
            DefaultItem::Cobblestone => 12,
            DefaultItem::Sandstone => 13,
            DefaultItem::Planks => 14,
            DefaultItem::Brick => 15,
            // Processed / dropped items
            DefaultItem::Coal => 16,
            DefaultItem::IronIngot => 17,
            DefaultItem::Log => 18,
            DefaultItem::Snowball => 19,
            DefaultItem::RockFragment => 20,
            DefaultItem::Crystal => 21,
            DefaultItem::RareMineral => 22,
            DefaultItem::WoodenPickaxe => 23,
            DefaultItem::StonePickaxe => 24,
            DefaultItem::IronPickaxe => 25,
        }
    }

    fn from_byte(b: u8) -> Self {
        match b {
            // Block-items (bytes 2–15 mirror DefaultTerrainVoxel)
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
            20 => DefaultItem::RockFragment,
            21 => DefaultItem::Crystal,
            22 => DefaultItem::RareMineral,
            23 => DefaultItem::WoodenPickaxe,
            24 => DefaultItem::StonePickaxe,
            25 => DefaultItem::IronPickaxe,
            // Bytes 0, 1, 3, 6, 9 and anything else → Empty
            _ => DefaultItem::Empty,
        }
    }

    fn is_empty(&self) -> bool {
        matches!(self, DefaultItem::Empty)
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── add ──────────────────────────────────────────────────────────────────

    #[test]
    fn test_inventory_add_and_count() {
        let mut inv = Inventory::<DefaultItem>::new(9);
        let leftover = inv.add(DefaultItem::IronOre, 5);
        assert_eq!(leftover, 0);
        assert_eq!(inv.count_of(DefaultItem::IronOre), 5);
    }

    #[test]
    fn test_inventory_add_stacks_same_type() {
        let mut inv = Inventory::<DefaultItem>::new(9);
        inv.add(DefaultItem::Crystal, 3);
        inv.add(DefaultItem::Crystal, 7);
        assert_eq!(inv.count_of(DefaultItem::Crystal), 10);
        // Should occupy only one slot.
        let filled = inv.slots.iter().filter(|s| s.is_some()).count();
        assert_eq!(filled, 1);
    }

    // ── max_stack ────────────────────────────────────────────────────────────

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    enum StackItem {
        #[default]
        Empty,
        /// Eight per slot.
        Ore,
        /// One per slot.
        Tool,
        /// Declares zero, which counts as one.
        Odd,
        /// No override.
        Loose,
    }

    impl ItemType for StackItem {
        fn name(&self) -> &'static str {
            "stack item"
        }
        fn color(&self) -> [f32; 4] {
            [1.0; 4]
        }
        fn to_byte(&self) -> u8 {
            *self as u8
        }
        fn from_byte(_: u8) -> Self {
            Self::default()
        }
        fn is_empty(&self) -> bool {
            matches!(self, Self::Empty)
        }
        fn max_stack(&self) -> u32 {
            match self {
                Self::Ore => 8,
                Self::Tool => 1,
                Self::Odd => 0,
                _ => u32::MAX,
            }
        }
    }

    fn counts(inv: &Inventory<StackItem>) -> Vec<u32> {
        inv.slots
            .iter()
            .map(|s| s.as_ref().map_or(0, |s| s.count))
            .collect()
    }

    #[test]
    fn an_item_stacks_without_limit_by_default() {
        assert_eq!(DefaultItem::IronOre.max_stack(), u32::MAX);
        let mut inv = Inventory::<StackItem>::new(3);

        assert_eq!(inv.add(StackItem::Loose, 5000), 0);

        assert_eq!(counts(&inv), vec![5000, 0, 0]);
    }

    #[test]
    fn add_opens_a_new_slot_when_a_stack_is_full() {
        let mut inv = Inventory::<StackItem>::new(4);

        assert_eq!(inv.add(StackItem::Ore, 20), 0);

        assert_eq!(counts(&inv), vec![8, 8, 4, 0]);
        assert_eq!(inv.count_of(StackItem::Ore), 20);
    }

    #[test]
    fn add_tops_up_a_partial_stack_before_opening_a_slot() {
        let mut inv = Inventory::<StackItem>::new(4);
        inv.add(StackItem::Ore, 5);

        assert_eq!(inv.add(StackItem::Ore, 5), 0);

        assert_eq!(counts(&inv), vec![8, 2, 0, 0]);
    }

    #[test]
    fn add_returns_what_does_not_fit_in_the_free_slots() {
        let mut inv = Inventory::<StackItem>::new(2);

        assert_eq!(inv.add(StackItem::Ore, 20), 4);

        assert_eq!(counts(&inv), vec![8, 8]);
        assert!(inv.is_full());
        assert_eq!(inv.add(StackItem::Ore, 1), 1, "a full inventory rejects it");
    }

    #[test]
    fn a_full_inventory_still_takes_what_fits_in_a_partial_stack() {
        let mut inv = Inventory::<StackItem>::new(2);
        inv.add(StackItem::Tool, 1);
        inv.add(StackItem::Ore, 5);
        assert!(inv.is_full());

        assert_eq!(inv.add(StackItem::Ore, 10), 7);

        assert_eq!(counts(&inv), vec![1, 8]);
    }

    #[test]
    fn a_freed_slot_takes_the_rest() {
        let mut inv = Inventory::<StackItem>::new(2);
        inv.add(StackItem::Tool, 1);
        inv.add(StackItem::Ore, 8);
        assert_eq!(inv.add(StackItem::Ore, 3), 3);

        inv.remove(StackItem::Tool, 1);

        assert_eq!(inv.add(StackItem::Ore, 3), 0);
        assert_eq!(inv.count_of(StackItem::Ore), 11);
    }

    #[test]
    fn one_per_slot_items_take_one_slot_each() {
        let mut inv = Inventory::<StackItem>::new(3);

        assert_eq!(inv.add(StackItem::Tool, 5), 2);

        assert_eq!(counts(&inv), vec![1, 1, 1]);
    }

    #[test]
    fn a_limit_of_zero_counts_as_one() {
        let mut inv = Inventory::<StackItem>::new(3);

        assert_eq!(inv.add(StackItem::Odd, 2), 0);

        assert_eq!(counts(&inv), vec![1, 1, 0]);
    }

    #[test]
    fn a_stack_already_above_the_limit_is_left_alone() {
        let mut inv = Inventory::<StackItem>::new(3);
        // As loaded from a file saved before the game set a limit.
        inv.slots[0] = Some(InventorySlot {
            item: StackItem::Ore,
            count: 50,
        });

        assert_eq!(inv.add(StackItem::Ore, 3), 0);

        assert_eq!(counts(&inv), vec![50, 3, 0]);
        assert_eq!(inv.remove(StackItem::Ore, 51), 51);
        assert_eq!(counts(&inv), vec![0, 2, 0]);
    }

    #[test]
    fn an_exchange_that_needs_more_slots_than_exist_changes_nothing() {
        let mut inv = Inventory::<StackItem>::new(2);
        inv.add(StackItem::Ore, 8);
        let before = inv.slots.clone();

        let result = inv.try_exchange_atomic(&[], &[(StackItem::Ore, 9)]);

        assert_eq!(result, Some(Err(ContainerExchangeError::CapacityExceeded)));
        assert_eq!(inv.slots, before);
        assert_eq!(
            inv.try_exchange_atomic(&[], &[(StackItem::Ore, 8)]),
            Some(Ok(()))
        );
        assert_eq!(counts(&inv), vec![8, 8]);
    }

    // ── remove ───────────────────────────────────────────────────────────────

    #[test]
    fn test_inventory_remove() {
        let mut inv = Inventory::<DefaultItem>::new(9);
        inv.add(DefaultItem::RockFragment, 10);
        let removed = inv.remove(DefaultItem::RockFragment, 4);
        assert_eq!(removed, 4);
        assert_eq!(inv.count_of(DefaultItem::RockFragment), 6);
    }

    #[test]
    fn test_inventory_remove_more_than_held_returns_actual() {
        let mut inv = Inventory::<DefaultItem>::new(9);
        inv.add(DefaultItem::RareMineral, 3);
        let removed = inv.remove(DefaultItem::RareMineral, 10);
        assert_eq!(removed, 3);
        assert_eq!(inv.count_of(DefaultItem::RareMineral), 0);
    }

    #[test]
    fn test_inventory_remove_clears_slot() {
        let mut inv = Inventory::<DefaultItem>::new(9);
        inv.add(DefaultItem::IronOre, 2);
        inv.remove(DefaultItem::IronOre, 2);
        assert!(inv.slots[0].is_none());
    }

    // ── full ─────────────────────────────────────────────────────────────────

    #[test]
    fn test_inventory_full() {
        let mut inv = Inventory::<DefaultItem>::new(2);
        inv.add(DefaultItem::IronOre, 1);
        inv.add(DefaultItem::Crystal, 1);
        assert!(inv.is_full());

        // Adding more should return a leftover.
        let leftover = inv.add(DefaultItem::RockFragment, 5);
        assert_eq!(leftover, 5);
    }

    // ── Container trait via Inventory ─────────────────────────────────────────

    #[test]
    fn container_trait_add_and_count() {
        let mut inv = Inventory::<DefaultItem>::new(9);
        let leftover = Container::add(&mut inv, DefaultItem::IronOre, 5);
        assert_eq!(leftover, 0);
        assert_eq!(Container::count_of(&inv, DefaultItem::IronOre), 5);
    }

    #[test]
    fn container_slot_at_out_of_bounds_returns_none() {
        let inv = Inventory::<DefaultItem>::new(9);
        assert!(Container::slot_at(&inv, 100).is_none());
    }

    #[test]
    fn container_iter_slots_yields_capacity_items() {
        let inv = Inventory::<DefaultItem>::new(9);
        assert_eq!(Container::iter_slots(&inv).count(), 9);
    }

    // ── ContainerComponent ───────────────────────────────────────────────────

    #[test]
    fn container_component_delegates_correctly() {
        let mut cc = ContainerComponent::<DefaultItem>::new(9);
        cc.add(DefaultItem::Crystal, 3);
        assert_eq!(cc.count_of(DefaultItem::Crystal), 3);
        assert_eq!(cc.0.count_of(DefaultItem::Crystal), 3);
    }

    #[test]
    fn container_component_slot_at_oob_no_panic() {
        let cc = ContainerComponent::<DefaultItem>::new(9);
        assert!(cc.slot_at(100).is_none());
    }

    fn stack(item: DefaultItem, count: u32) -> Option<InventorySlot<DefaultItem>> {
        Some(InventorySlot { item, count })
    }

    #[test]
    fn exchange_normalizes_duplicates_and_uses_freed_capacity() {
        let mut inv = Inventory::new(1);
        inv.add(DefaultItem::IronOre, 4);
        assert_eq!(
            inv.try_exchange_atomic(
                &[(DefaultItem::IronOre, 2), (DefaultItem::IronOre, 2)],
                &[(DefaultItem::Crystal, 1), (DefaultItem::Crystal, 2)],
            ),
            Some(Ok(()))
        );
        assert_eq!(inv.slots, vec![stack(DefaultItem::Crystal, 3)]);
        assert_eq!(inv.capacity(), 1);
    }

    #[test]
    fn exchange_failure_preserves_exact_sparse_layout() {
        let original = Inventory {
            slots: vec![
                stack(DefaultItem::IronOre, 2),
                None,
                stack(DefaultItem::IronOre, 1),
                stack(DefaultItem::Crystal, 7),
            ],
        };
        let requests = [
            (
                vec![(DefaultItem::IronOre, 2), (DefaultItem::IronOre, 2)],
                vec![],
                ContainerExchangeError::InsufficientItems,
            ),
            (
                vec![(DefaultItem::IronOre, 1)],
                vec![(DefaultItem::Wood, 1), (DefaultItem::Sand, 1)],
                ContainerExchangeError::CapacityExceeded,
            ),
            (
                vec![(DefaultItem::IronOre, 1)],
                vec![(DefaultItem::Crystal, u32::MAX)],
                ContainerExchangeError::CapacityExceeded,
            ),
            (
                vec![(DefaultItem::IronOre, u32::MAX), (DefaultItem::IronOre, 1)],
                vec![],
                ContainerExchangeError::InvalidRequest,
            ),
            (
                vec![],
                vec![(DefaultItem::Crystal, u32::MAX), (DefaultItem::Crystal, 1)],
                ContainerExchangeError::InvalidRequest,
            ),
            (
                vec![(DefaultItem::Empty, 1)],
                vec![],
                ContainerExchangeError::InvalidRequest,
            ),
            (
                vec![],
                vec![(DefaultItem::Empty, 1)],
                ContainerExchangeError::InvalidRequest,
            ),
        ];
        for (remove, add, error) in requests {
            let mut inv = original.clone();
            assert_eq!(inv.try_exchange_atomic(&remove, &add), Some(Err(error)));
            assert_eq!(inv.slots, original.slots);
        }
    }

    #[test]
    fn exchange_same_input_outputs_and_existing_duplicate_stacks() {
        let mut inv = Inventory {
            slots: vec![
                stack(DefaultItem::IronOre, 2),
                None,
                stack(DefaultItem::IronOre, 3),
                stack(DefaultItem::Crystal, 4),
            ],
        };
        assert_eq!(
            inv.try_exchange_atomic(
                &[(DefaultItem::IronOre, 4)],
                &[
                    (DefaultItem::IronOre, 2),
                    (DefaultItem::Crystal, 1),
                    (DefaultItem::IronOre, 3)
                ],
            ),
            Some(Ok(()))
        );
        assert_eq!(
            inv.slots,
            vec![
                None,
                None,
                stack(DefaultItem::IronOre, 6),
                stack(DefaultItem::Crystal, 5)
            ]
        );
    }

    #[test]
    fn add_bounds_aggregate_headroom_and_returns_every_leftover() {
        let mut inv = Inventory {
            slots: vec![
                stack(DefaultItem::Crystal, u32::MAX - 10),
                None,
                stack(DefaultItem::Crystal, 5),
            ],
        };
        assert_eq!(inv.add(DefaultItem::Crystal, 8), 3);
        assert_eq!(inv.count_of(DefaultItem::Crystal), u32::MAX);
        assert_eq!(inv.slots[0], stack(DefaultItem::Crystal, u32::MAX - 5));
        assert_eq!(inv.slots[2], stack(DefaultItem::Crystal, 5));
        assert!(inv.slots[1].is_none());
        let before = inv.slots.clone();
        assert_eq!(inv.add(DefaultItem::Crystal, u32::MAX), u32::MAX);
        assert_eq!(inv.slots, before);
        let mut full = Inventory::new(1);
        full.add(DefaultItem::IronOre, 1);
        assert_eq!(full.add(DefaultItem::Crystal, u32::MAX), u32::MAX);
    }

    #[test]
    fn malformed_sources_reject_exchange_and_add_without_mutation() {
        let invalid = [
            Inventory {
                slots: vec![stack(DefaultItem::IronOre, 0)],
            },
            Inventory {
                slots: vec![stack(DefaultItem::Empty, 1)],
            },
            Inventory {
                slots: vec![
                    stack(DefaultItem::IronOre, u32::MAX),
                    stack(DefaultItem::IronOre, 1),
                ],
            },
        ];
        for mut inv in invalid {
            let before = inv.slots.clone();
            assert_eq!(
                inv.validate_integrity(),
                Err(ContainerExchangeError::InvalidContainer)
            );
            assert_eq!(
                inv.try_exchange_atomic(&[], &[]),
                Some(Err(ContainerExchangeError::InvalidContainer))
            );
            assert_eq!(inv.add(DefaultItem::Crystal, 5), 5);
            assert_eq!(inv.slots, before);
        }
    }

    #[test]
    fn count_of_defensively_saturates_invalid_totals() {
        let inv = Inventory {
            slots: vec![
                stack(DefaultItem::Crystal, u32::MAX),
                stack(DefaultItem::Crystal, u32::MAX),
                stack(DefaultItem::IronOre, 3),
            ],
        };
        assert_eq!(inv.count_of(DefaultItem::Crystal), u32::MAX);
        assert_eq!(inv.count_of(DefaultItem::IronOre), 3);
    }

    #[test]
    fn empty_lists_zero_quantities_and_zero_capacity_are_valid() {
        let mut inv = Inventory::<DefaultItem>::new(0);
        assert_eq!(inv.validate_integrity(), Ok(()));
        assert_eq!(inv.try_exchange_atomic(&[], &[]), Some(Ok(())));
        assert_eq!(
            inv.try_exchange_atomic(&[(DefaultItem::Empty, 0)], &[(DefaultItem::Empty, 0)]),
            Some(Ok(()))
        );
        assert_eq!(inv.add(DefaultItem::Empty, 0), 0);
        assert_eq!(inv.add(DefaultItem::Empty, 1), 1);
        assert_eq!(inv.add(DefaultItem::Crystal, 1), 1);
        assert!(inv.slots.is_empty());
    }

    #[test]
    fn normalization_uses_equality_not_serialized_bytes_and_keeps_order() {
        assert_eq!(
            DefaultItem::IronOre.to_byte(),
            DefaultItem::IronOreItem.to_byte()
        );
        assert_ne!(DefaultItem::IronOre, DefaultItem::IronOreItem);
        assert_eq!(
            normalize_quantities(&[
                (DefaultItem::Empty, 0),
                (DefaultItem::IronOreItem, 1),
                (DefaultItem::Crystal, 0),
                (DefaultItem::IronOre, 2),
                (DefaultItem::IronOreItem, 3),
                (DefaultItem::Crystal, 5),
            ]),
            Ok(vec![
                (DefaultItem::IronOreItem, 4),
                (DefaultItem::IronOre, 2),
                (DefaultItem::Crystal, 5)
            ])
        );
    }

    // Deliberately no Debug/Serialize derives and no is_empty override for Default.
    #[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
    enum MinimalItem {
        #[default]
        DefaultSentinel,
        OtherSentinel,
        Live,
    }

    impl ItemType for MinimalItem {
        fn name(&self) -> &'static str {
            "minimal"
        }
        fn color(&self) -> [f32; 4] {
            [1.0; 4]
        }
        fn to_byte(&self) -> u8 {
            1
        }
        fn from_byte(_: u8) -> Self {
            Self::default()
        }
        fn is_empty(&self) -> bool {
            *self == Self::OtherSentinel
        }
    }

    #[test]
    fn exchange_requires_no_new_item_bounds_and_rejects_both_sentinels() {
        let mut inv = Inventory::<MinimalItem>::new(1);
        assert_eq!(inv.add(MinimalItem::DefaultSentinel, 1), 1);
        assert_eq!(inv.add(MinimalItem::OtherSentinel, 1), 1);
        assert_eq!(
            inv.try_exchange_atomic(&[], &[(MinimalItem::Live, 1)]),
            Some(Ok(()))
        );
        for sentinel in [MinimalItem::DefaultSentinel, MinimalItem::OtherSentinel] {
            assert_eq!(
                inv.try_exchange_atomic(&[(sentinel, 1)], &[]),
                Some(Err(ContainerExchangeError::InvalidRequest))
            );
            assert_eq!(
                inv.try_exchange_atomic(&[], &[(sentinel, 1)]),
                Some(Err(ContainerExchangeError::InvalidRequest))
            );
            assert_eq!(
                inv.try_exchange_atomic(&[(sentinel, 0)], &[(sentinel, 0)]),
                Some(Ok(()))
            );
            let invalid = Inventory {
                slots: vec![Some(InventorySlot {
                    item: sentinel,
                    count: 1,
                })],
            };
            assert_eq!(
                invalid.validate_integrity(),
                Err(ContainerExchangeError::InvalidContainer)
            );
        }
        assert_eq!(inv.count_of(MinimalItem::Live), 1);
    }

    #[test]
    fn component_atomic_exchange_matches_inventory_success_and_failure() {
        let mut inv = Inventory::new(1);
        inv.add(DefaultItem::IronOre, 4);
        let mut component = ContainerComponent(inv.clone());
        for (remove, add) in [
            (
                vec![(DefaultItem::IronOre, 4)],
                vec![(DefaultItem::Crystal, 3)],
            ),
            (vec![], vec![(DefaultItem::Wood, 1)]),
            (vec![(DefaultItem::Crystal, 4)], vec![]),
            (vec![], vec![(DefaultItem::Empty, 1)]),
        ] {
            assert_eq!(
                component.try_exchange_atomic(&remove, &add),
                inv.try_exchange_atomic(&remove, &add)
            );
            assert_eq!(component.0.slots, inv.slots);
            assert_eq!(Container::capacity(&component), inv.capacity());
        }
        component.0.slots[0] = Some(InventorySlot {
            item: DefaultItem::Wood,
            count: 0,
        });
        let before = component.0.slots.clone();
        assert_eq!(
            component.try_exchange_atomic(&[], &[]),
            Some(Err(ContainerExchangeError::InvalidContainer))
        );
        assert_eq!(component.0.slots, before);
    }
}

#[cfg(test)]
mod player_inventory_tests {
    use super::*;
    use crate::items::{HOTBAR_SLOTS, HotbarLayout};

    fn stack(item: DefaultItem, count: u32) -> InventorySlot<DefaultItem> {
        InventorySlot { item, count }
    }

    const DISTINCT: [DefaultItem; 9] = [
        DefaultItem::RockFragment,
        DefaultItem::IronOre,
        DefaultItem::Crystal,
        DefaultItem::RareMineral,
        DefaultItem::Dirt,
        DefaultItem::Sand,
        DefaultItem::Wood,
        DefaultItem::Gravel,
        DefaultItem::Snow,
    ];

    #[test]
    fn new_player_inventory_has_nine_hotbar_slots_and_empty_equipment() {
        let inventory = PlayerInventory::<DefaultItem>::new();
        assert_eq!(inventory.hotbar().capacity(), HOTBAR_SLOTS);
        assert_eq!(Container::capacity(&inventory), HOTBAR_SLOTS);
        assert!(inventory.hotbar().slots().iter().all(Option::is_none));
        assert!(inventory.equipment().is_none());
        let default = PlayerInventory::<DefaultItem>::default();
        assert_eq!(default.hotbar().capacity(), HOTBAR_SLOTS);
    }

    #[test]
    fn with_layout_follows_the_layout() {
        let inventory =
            PlayerInventory::<DefaultItem>::with_layout(&HotbarLayout::with_hotbar_slots(14));
        assert_eq!(inventory.hotbar().capacity(), 14);
        let inventory = PlayerInventory::<DefaultItem>::with_layout(&HotbarLayout::default());
        assert_eq!(inventory.hotbar().capacity(), HOTBAR_SLOTS);
    }

    #[test]
    fn pickup_never_fills_the_equipment_slot() {
        let mut inventory = PlayerInventory::<DefaultItem>::new();
        for item in DISTINCT {
            assert_eq!(inventory.add(item, 1), 0);
        }
        assert!(inventory.is_full());
        assert_eq!(inventory.add(DefaultItem::Coal, 3), 3);
        assert!(inventory.equipment().is_none());
        assert_eq!(inventory.count_of(DefaultItem::Coal), 0);
    }

    #[test]
    fn count_and_remove_ignore_the_equipment_slot() {
        let mut inventory = PlayerInventory::<DefaultItem>::new();
        inventory
            .set_equipment(Some(stack(DefaultItem::IronOre, 4)))
            .unwrap();
        assert_eq!(inventory.count_of(DefaultItem::IronOre), 0);
        assert_eq!(inventory.remove(DefaultItem::IronOre, 4), 0);
        assert_eq!(inventory.equipment(), Some(&stack(DefaultItem::IronOre, 4)));
    }

    #[test]
    fn swap_trades_a_hotbar_stack_with_the_equipment() {
        let mut inventory = PlayerInventory::<DefaultItem>::new();
        inventory
            .set_hotbar_slot(2, Some(stack(DefaultItem::Wood, 5)))
            .unwrap();
        inventory
            .set_equipment(Some(stack(DefaultItem::Crystal, 1)))
            .unwrap();
        inventory.swap_equipment_with_hotbar(2).unwrap();
        assert_eq!(
            inventory.hotbar_slot(2),
            Some(&stack(DefaultItem::Crystal, 1))
        );
        assert_eq!(inventory.equipment(), Some(&stack(DefaultItem::Wood, 5)));
        // Swapping with an empty slot moves the stack.
        inventory.swap_equipment_with_hotbar(0).unwrap();
        assert!(inventory.equipment().is_none());
        assert_eq!(inventory.hotbar_slot(0), Some(&stack(DefaultItem::Wood, 5)));
        assert_eq!(
            inventory.swap_equipment_with_hotbar(9),
            Err(InventorySlotError::OutOfRange)
        );
    }

    #[test]
    fn take_and_partial_removal_from_one_slot() {
        let mut inventory = PlayerInventory::<DefaultItem>::new();
        inventory
            .set_hotbar_slot(1, Some(stack(DefaultItem::Dirt, 3)))
            .unwrap();
        inventory
            .set_hotbar_slot(4, Some(stack(DefaultItem::Dirt, 3)))
            .unwrap();
        assert_eq!(inventory.remove_from_hotbar_slot(4, 2), 2);
        assert_eq!(inventory.hotbar_slot(1), Some(&stack(DefaultItem::Dirt, 3)));
        assert_eq!(inventory.remove_from_hotbar_slot(4, 5), 1);
        assert!(inventory.hotbar_slot(4).is_none());
        assert_eq!(
            inventory.take_hotbar_slot(1),
            Some(stack(DefaultItem::Dirt, 3))
        );
        assert!(inventory.hotbar_slot(1).is_none());
        assert_eq!(inventory.take_equipment(), None);
    }

    #[test]
    fn invalid_slot_writes_change_nothing() {
        let mut inventory = Inventory::<DefaultItem>::new(9);
        assert_eq!(
            inventory.set_slot(3, Some(stack(DefaultItem::Dirt, 0))),
            Err(InventorySlotError::InvalidStack)
        );
        assert_eq!(
            inventory.set_slot(3, Some(stack(DefaultItem::Empty, 2))),
            Err(InventorySlotError::InvalidStack)
        );
        assert_eq!(
            inventory.set_slot(9, Some(stack(DefaultItem::Dirt, 1))),
            Err(InventorySlotError::OutOfRange)
        );
        inventory
            .set_slot(0, Some(stack(DefaultItem::Dirt, u32::MAX)))
            .unwrap();
        assert_eq!(
            inventory.set_slot(1, Some(stack(DefaultItem::Dirt, 1))),
            Err(InventorySlotError::InvalidStack)
        );
        assert!(inventory.slots()[1..].iter().all(Option::is_none));
        // Replacing the stack that holds the total is fine.
        assert_eq!(
            inventory.set_slot(0, Some(stack(DefaultItem::Dirt, 7))),
            Ok(Some(stack(DefaultItem::Dirt, u32::MAX)))
        );

        let mut player = PlayerInventory::<DefaultItem>::new();
        assert_eq!(
            player.set_equipment(Some(stack(DefaultItem::Dirt, 0))),
            Err(InventorySlotError::InvalidStack)
        );
        assert!(player.equipment().is_none());
    }
}
