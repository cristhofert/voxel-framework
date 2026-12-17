//! Inventory serialisation and deserialisation to/from JSON files on disk.
//!
//! [`save_player_inventory`] and [`load_player_inventory`] convert the
//! [`PlayerInventory`] (hotbar and equipment slot) to and from JSON; the loader
//! also reads the file [`save_inventory`] wrote from a former primary
//! container and returns the stacks that do not fit. [`save_inventory`] and
//! [`load_inventory`] convert a general [`crate::items::inventory::Inventory`].
//! The formats are intentionally simple and hand-editable. The rest of this
//! page describes the `Inventory` format; the atomic write contract applies
//! to both.
//!
//! # File format
//!
//! The JSON file is a single object with two top-level fields:
//!
//! ```json
//! {
//!   "capacity": 3,
//!   "slots": [
//!     null,
//!     { "item_byte": 2, "count": 7 },
//!     null
//!   ]
//! }
//! ```
//!
//! * `capacity` — the maximum slot count of the original inventory.
//! * `slots` — one entry per slot; `null` for empty slots, or an object with
//!   `item_byte` (the value returned by [`crate::items::inventory::ItemType::to_byte`])
//!   and `count`.
//!
//! # Save / load contract
//!
//! * [`save_inventory`] validates the source and decoded byte-alias totals, creates missing parent directories,
//!   and replaces the destination with a synced sibling temporary file. Errors
//!   before replacement leave an existing save untouched.
//! * [`load_inventory`] restores the inventory with the same `capacity` and
//!   slot layout. Zero counts and bytes decoded as default/empty become `None`
//!   at the same index; malformed layout or overflowing item totals are rejected.
//! * The file is written by the same atomic writer as every other file the
//!   framework saves. Existing regular-file permissions are preserved; a new
//!   file gets the default permissions of the platform. Final symlinks are
//!   followed without replacing the link, on both save and load. Dangling
//!   links, nonregular/read-only targets, and Unix multiply hard-linked
//!   targets are rejected.
//! * Replacement provides whole-snapshot visibility, not transaction isolation
//!   between writers or universal power-cut durability. Parent directories must
//!   be trusted: hostile namespace races and preservation of existing ownership,
//!   ACLs, and extended attributes are outside this contract.
//! * Both functions propagate I/O and JSON errors as `Box<dyn std::error::Error>`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

use super::hotbar::HotbarLayout;
use super::inventory::{Inventory, InventorySlot, ItemType, PlayerInventory};

// ─── On-disk format ──────────────────────────────────────────────────────────

/// Serialisable representation of an [`InventorySlot`].
#[derive(Serialize, Deserialize)]
struct SlotDto {
    item_byte: u8,
    count: u32,
}

/// Serialisable representation of an [`Inventory`].
#[derive(Serialize, Deserialize)]
struct InventoryDto {
    capacity: usize,
    slots: Vec<Option<SlotDto>>,
}

/// Version written in the `format` field of a saved [`PlayerInventory`].
const PLAYER_INVENTORY_FORMAT: u32 = 2;

/// Serialisable representation of a [`PlayerInventory`].
#[derive(Serialize, Deserialize)]
struct PlayerInventoryDto {
    format: u32,
    hotbar: Vec<Option<SlotDto>>,
    equipment: Option<SlotDto>,
}

/// What `load_player_inventory` accepts: the current format, or the file
/// `save_inventory` wrote from a former primary container.
#[derive(Deserialize)]
#[serde(untagged)]
enum StoredPlayerInventory {
    Current(PlayerInventoryDto),
    Legacy(InventoryDto),
}

fn slot_dto<I: ItemType>(slot: &InventorySlot<I>) -> SlotDto {
    SlotDto {
        item_byte: slot.item.to_byte(),
        count: slot.count,
    }
}

/// Zero counts and bytes that decode to a default/empty item become `None`.
fn decode_slot<I: ItemType>(slot: Option<&SlotDto>) -> Option<InventorySlot<I>> {
    slot.and_then(|s| {
        let item = I::from_byte(s.item_byte);
        (s.count > 0 && item != I::default() && !item.is_empty()).then_some(InventorySlot {
            item,
            count: s.count,
        })
    })
}

fn decode_slots<I: ItemType>(
    slots: &[Option<SlotDto>],
    error_kind: io::ErrorKind,
) -> io::Result<Inventory<I>> {
    Inventory::from_slots(
        slots
            .iter()
            .map(|slot| decode_slot(slot.as_ref()))
            .collect(),
    )
    .map_err(|_| io::Error::new(error_kind, "invalid inventory item totals"))
}

// ─── save_inventory ───────────────────────────────────────────────────────────

/// Writes `inventory` to a pretty-printed JSON file at `path`.
///
/// Creates the file and any missing parent directories.  If the file already
/// exists it is replaced atomically after writing and syncing a sibling temporary
/// file. Pre-replacement failures preserve the old bytes and remove the temporary
/// file. Existing permissions and final symlinks are preserved; a new file gets
/// the default permissions of the platform. No old-file deletion or direct-write
/// fallback is used. See the module contract for metadata/durability limitations.
///
/// # Parameters
///
/// * `inventory` — the [`crate::items::inventory::Inventory`] to serialise.
/// * `path` — filesystem path for the output file (e.g. `"saves/inventory.json"`).
///
/// # Errors
///
/// Returns a boxed error if:
/// * The inventory shape, live stacks, runtime or decoded byte-alias totals are invalid
///   ([`std::io::ErrorKind::InvalidInput`]).
/// * The target is dangling, nonregular, read-only, or multiply hard-linked on Unix.
/// * A parent directory cannot be created ([`std::io::Error`]).
/// * The JSON cannot be serialised ([`serde_json::Error`]).
/// * The file cannot be written ([`std::io::Error`]).
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::items::{DefaultItem, Inventory, save_inventory};
///
/// let mut inv = Inventory::<DefaultItem>::new(36);
/// inv.add(DefaultItem::IronOre, 5);
/// save_inventory(&inv, "saves/player.json").expect("failed to save inventory");
/// ```
pub fn save_inventory<I: ItemType + Serialize>(
    inventory: &Inventory<I>,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    inventory
        .validate_integrity()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid inventory source"))?;
    let dto = InventoryDto {
        capacity: inventory.capacity(),
        slots: inventory
            .slots()
            .iter()
            .map(|slot| slot.as_ref().map(slot_dto))
            .collect(),
    };

    // Byte aliases can collapse distinct runtime items into one decoded item.
    // Validate exactly what load will reconstruct before touching the filesystem.
    decode_inventory::<I>(&dto, io::ErrorKind::InvalidInput)?;
    write_json_atomically(&serde_json::to_vec_pretty(&dto)?, Path::new(path))?;
    Ok(())
}

/// Creates the missing parent directories of `path`, then replaces the file
/// with `json` through the framework's one atomic writer.
fn write_json_atomically(json: &[u8], path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && fs::symlink_metadata(path).is_err()
    {
        fs::create_dir_all(parent)?;
    }
    crate::atomic_write::atomic_write(path, json)
}

// ─── load_inventory ───────────────────────────────────────────────────────────

/// Reads and deserialises an [`crate::items::inventory::Inventory`] from the
/// JSON file at `path`.
///
/// Zero counts and `item_byte` values decoded as `I::default()` or `is_empty()`
/// become empty slots at their original indexes. Live duplicate stacks are not
/// merged. Capacity must equal the slot vector length, and the total of each
/// item (by equality) must fit in `u32`.
///
/// # Parameters
///
/// * `path` — filesystem path of the JSON file written by [`save_inventory`].
///
/// # Errors
///
/// Returns a boxed error if:
/// * Capacity/layout or item totals are invalid ([`std::io::ErrorKind::InvalidData`]).
/// * The file does not exist or cannot be read ([`std::io::Error`]).
/// * The file contents are not valid JSON or do not match the expected schema
///   ([`serde_json::Error`]).
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::items::{DefaultItem, load_inventory};
///
/// let inv = load_inventory::<DefaultItem>("saves/player.json")
///     .expect("failed to load inventory");
/// println!("iron ore: {}", inv.count_of(DefaultItem::IronOre));
/// ```
pub fn load_inventory<I: ItemType + for<'de> Deserialize<'de>>(
    path: &str,
) -> Result<Inventory<I>, Box<dyn std::error::Error>> {
    let json = fs::read_to_string(crate::atomic_write::read_target(Path::new(path))?)?;
    let dto: InventoryDto = serde_json::from_str(&json)?;
    Ok(decode_inventory::<I>(&dto, io::ErrorKind::InvalidData)?)
}

fn decode_inventory<I: ItemType>(
    dto: &InventoryDto,
    error_kind: io::ErrorKind,
) -> io::Result<Inventory<I>> {
    if dto.capacity != dto.slots.len() {
        return Err(io::Error::new(
            error_kind,
            "inventory capacity does not match slot count",
        ));
    }

    decode_slots(&dto.slots, error_kind)
}

// ─── Player inventory ────────────────────────────────────────────────────────

/// A [`PlayerInventory`] read by [`load_player_inventory`], and the stacks
/// that did not fit in it.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPlayerInventory<I: ItemType> {
    /// The inventory, with the hotbar size of the layout given to the loader.
    pub inventory: PlayerInventory<I>,
    /// Stacks of the file that found no room in the hotbar, in file order.
    /// Empty unless the file has more stacks than the hotbar has room for (a
    /// file from a larger container or a larger layout). The game decides
    /// where they go, for example a container of its own; they are not
    /// dropped by the loader.
    pub overflow: Vec<InventorySlot<I>>,
}

/// Writes a [`PlayerInventory`] to a pretty-printed JSON file at `path`.
///
/// The file holds `"format": 2`, a `hotbar` array with one entry per hotbar
/// slot and an `equipment` entry; each entry is `null` or
/// `{ "item_byte", "count" }`. The write is atomic and follows the same
/// rules as [`save_inventory`].
///
/// A framework older than 0.15 cannot read this file.
///
/// # Errors
///
/// As [`save_inventory`].
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::items::{DefaultItem, PlayerInventory, save_player_inventory};
///
/// let mut inventory = PlayerInventory::<DefaultItem>::new();
/// inventory.add(DefaultItem::IronOre, 5);
/// save_player_inventory(&inventory, "worlds/world/inventory.json").expect("failed to save");
/// ```
pub fn save_player_inventory<I: ItemType>(
    inventory: &PlayerInventory<I>,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "invalid inventory source");
    let hotbar = inventory.hotbar();
    hotbar.validate_integrity().map_err(|_| invalid())?;
    let dto = PlayerInventoryDto {
        format: PLAYER_INVENTORY_FORMAT,
        hotbar: hotbar
            .slots()
            .iter()
            .map(|slot| slot.as_ref().map(slot_dto))
            .collect(),
        equipment: inventory.equipment().map(slot_dto),
    };
    // Validate exactly what load will reconstruct (byte aliases).
    decode_slots::<I>(&dto.hotbar, io::ErrorKind::InvalidInput)?;
    write_json_atomically(&serde_json::to_vec_pretty(&dto)?, Path::new(path))?;
    Ok(())
}

/// Reads a [`PlayerInventory`] with the hotbar size of `layout`.
///
/// Accepts the file of [`save_player_inventory`] and the file
/// [`save_inventory`] wrote from a former primary container (its equipment
/// is empty). A stack stored at an index below the hotbar size keeps its
/// slot; every other stack is added to the hotbar (topping up stacks of the
/// same item, then free slots), and what finds no room is returned in
/// [`LoadedPlayerInventory::overflow`]. No item is lost. Zero counts and
/// unknown items become empty slots, as in [`load_inventory`].
///
/// # Errors
///
/// I/O and JSON errors; [`std::io::ErrorKind::InvalidData`] for an unknown
/// `format`, a legacy `capacity` that does not match its slots, or item
/// totals above `u32::MAX`.
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::items::{DefaultItem, HotbarLayout, load_player_inventory};
///
/// let loaded = load_player_inventory::<DefaultItem>(
///     "worlds/world/inventory.json",
///     &HotbarLayout::default(),
/// )
/// .expect("failed to load");
/// assert!(loaded.overflow.is_empty(), "the game decides where these go");
/// ```
pub fn load_player_inventory<I: ItemType>(
    path: &str,
    layout: &HotbarLayout,
) -> Result<LoadedPlayerInventory<I>, Box<dyn std::error::Error>> {
    let json = fs::read_to_string(crate::atomic_write::read_target(Path::new(path))?)?;
    let kind = io::ErrorKind::InvalidData;
    let (stored, equipment) = match serde_json::from_str::<StoredPlayerInventory>(&json)? {
        StoredPlayerInventory::Current(dto) => {
            if dto.format != PLAYER_INVENTORY_FORMAT {
                return Err(io::Error::new(kind, "unknown player inventory format").into());
            }
            (
                decode_slots::<I>(&dto.hotbar, kind)?,
                decode_slot::<I>(dto.equipment.as_ref()),
            )
        }
        StoredPlayerInventory::Legacy(dto) => (decode_inventory::<I>(&dto, kind)?, None),
    };

    let mut hotbar = Inventory::new(layout.hotbar_slots());
    let mut pending = Vec::new();
    for (index, slot) in stored.slots().iter().enumerate() {
        let Some(slot) = slot.clone() else {
            continue;
        };
        if index < hotbar.capacity() {
            // Totals were validated on the whole file, so this cannot fail.
            hotbar
                .set_slot(index, Some(slot))
                .map_err(|_| io::Error::new(kind, "invalid inventory item totals"))?;
        } else {
            pending.push(slot);
        }
    }
    let overflow = pending
        .into_iter()
        .filter_map(|slot| {
            let left = hotbar.add(slot.item, slot.count);
            (left > 0).then_some(InventorySlot {
                item: slot.item,
                count: left,
            })
        })
        .collect();
    Ok(LoadedPlayerInventory {
        inventory: PlayerInventory::from_parts(hotbar, equipment),
        overflow,
    })
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::DefaultItem;
    use crate::test_support::SharedByteItem;
    use std::path::PathBuf;
    use tempfile::NamedTempFile;

    fn inventory_of<I: ItemType>(slots: Vec<Option<InventorySlot<I>>>) -> Inventory<I> {
        let mut inventory = Inventory::new(slots.len());
        *inventory.slots_mut_for_test() = slots;
        inventory
    }

    fn sample(count: u32) -> Inventory<DefaultItem> {
        inventory_of(vec![
            None,
            Some(InventorySlot {
                item: DefaultItem::IronOre,
                count,
            }),
            None,
            Some(InventorySlot {
                item: DefaultItem::Coal,
                count: 3,
            }),
            Some(InventorySlot {
                item: DefaultItem::IronOre,
                count: 2,
            }),
        ])
    }

    fn assert_layout<I: ItemType>(actual: &Inventory<I>, expected: &Inventory<I>) {
        assert_eq!(actual.capacity(), expected.capacity());
        for (actual, expected) in actual.slots().iter().zip(expected.slots()) {
            match (actual, expected) {
                (None, None) => {}
                (Some(actual), Some(expected)) => {
                    assert!(actual.item == expected.item);
                    assert_eq!(actual.count, expected.count);
                }
                _ => panic!("slot layout changed"),
            }
        }
    }

    fn io_kind(error: &(dyn std::error::Error + 'static)) -> io::ErrorKind {
        error.downcast_ref::<io::Error>().expect("I/O error").kind()
    }

    fn entries(directory: &Path) -> Vec<PathBuf> {
        let mut entries: Vec<_> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        entries.sort();
        entries
    }

    #[test]
    fn test_save_and_load_roundtrip() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("inventory.json");
        let inventory = sample(7);
        save_inventory(&inventory, path.to_str().unwrap()).unwrap();
        let loaded = load_inventory::<DefaultItem>(path.to_str().unwrap()).unwrap();
        assert_layout(&loaded, &inventory);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json.as_object().unwrap().len(), 2);
        assert_eq!(json["capacity"], 5);
        assert_eq!(
            json["slots"][1]["item_byte"],
            DefaultItem::IronOre.to_byte()
        );
        assert_eq!(json["slots"][1]["count"], 7);
        assert_eq!(json["slots"][1].as_object().unwrap().len(), 2);
        assert_eq!(entries(directory.path()), vec![path]);
    }

    #[test]
    fn zero_capacity_roundtrip_and_nested_parent_creation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/saves/empty.json");
        let inventory = Inventory::<DefaultItem>::new(0);
        save_inventory(&inventory, path.to_str().unwrap()).unwrap();
        assert_layout(
            &load_inventory::<DefaultItem>(path.to_str().unwrap()).unwrap(),
            &inventory,
        );
    }

    #[test]
    fn bare_basename_save_without_changing_current_directory() {
        // TempPath closes the initial handle (important on Windows), owns cleanup,
        // and gives this test a unique basename without changing process-wide cwd.
        let guard = NamedTempFile::new_in(".").unwrap().into_temp_path();
        let basename = guard.file_name().unwrap().to_str().unwrap();
        let inventory = sample(4);
        save_inventory(&inventory, basename).unwrap();
        assert_layout(
            &load_inventory::<DefaultItem>(basename).unwrap(),
            &inventory,
        );
    }

    #[test]
    fn invalid_source_preserves_old_file_or_missing_destination() {
        let directory = tempfile::tempdir().unwrap();
        let old = directory.path().join("old.json");
        let absent = directory.path().join("missing/absent.json");
        fs::write(&old, b"old bytes").unwrap();
        let mut zero = sample(1);
        zero.slots_mut_for_test()[1].as_mut().unwrap().count = 0;
        let mut sentinel = sample(1);
        sentinel.slots_mut_for_test()[1].as_mut().unwrap().item = DefaultItem::Empty;
        let overflow = sample(u32::MAX);
        for inventory in [zero, sentinel, overflow] {
            for target in [&old, &absent] {
                let error = save_inventory(&inventory, target.to_str().unwrap()).unwrap_err();
                assert_eq!(io_kind(error.as_ref()), io::ErrorKind::InvalidInput);
                assert_eq!(fs::read(&old).unwrap(), b"old bytes");
                assert!(!absent.parent().unwrap().exists());
                assert_eq!(entries(directory.path()), vec![old.clone()]);
            }
        }
    }

    fn aliased_inventory(count: u32) -> Inventory<SharedByteItem> {
        inventory_of(vec![
            Some(InventorySlot {
                item: SharedByteItem::Ore,
                count,
            }),
            None,
            Some(InventorySlot {
                item: SharedByteItem::OreAlias,
                count: 1,
            }),
        ])
    }

    #[test]
    fn save_valid_byte_aliases_loads_collapsed_items_at_original_indexes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("inventory.json");
        let inventory = aliased_inventory(u32::MAX - 1);
        assert_ne!(SharedByteItem::Ore, SharedByteItem::OreAlias);
        assert_eq!(
            SharedByteItem::Ore.to_byte(),
            SharedByteItem::OreAlias.to_byte()
        );
        assert!(inventory.validate_integrity().is_ok());
        save_inventory(&inventory, path.to_str().unwrap()).unwrap();
        let loaded = load_inventory::<SharedByteItem>(path.to_str().unwrap()).unwrap();
        let mut expected = inventory;
        expected.slots_mut_for_test()[2].as_mut().unwrap().item = SharedByteItem::Ore;
        assert_layout(&loaded, &expected);
        assert_eq!(loaded.count_of(SharedByteItem::Ore), u32::MAX);
        assert_eq!(entries(directory.path()), vec![path]);
    }

    #[test]
    fn save_rejects_byte_alias_overflow_before_filesystem_changes() {
        let directory = tempfile::tempdir().unwrap();
        let old = directory.path().join("old.json");
        let absent = directory.path().join("missing/absent.json");
        let original = sample(7);
        save_inventory(&original, old.to_str().unwrap()).unwrap();
        let old_bytes = fs::read(&old).unwrap();
        let inventory = aliased_inventory(u32::MAX);
        // Runtime equality considers these different items; only decoded totals overflow.
        assert!(inventory.validate_integrity().is_ok());
        for target in [&old, &absent] {
            let error = save_inventory(&inventory, target.to_str().unwrap()).unwrap_err();
            assert_eq!(io_kind(error.as_ref()), io::ErrorKind::InvalidInput);
            assert_eq!(fs::read(&old).unwrap(), old_bytes);
            assert_layout(
                &load_inventory::<DefaultItem>(old.to_str().unwrap()).unwrap(),
                &original,
            );
            assert!(!absent.parent().unwrap().exists());
            assert_eq!(entries(directory.path()), vec![old.clone()]);
        }
    }

    #[test]
    fn load_rejects_missing_malformed_schema_shape_and_overflow() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("inventory.json");
        let error = load_inventory::<DefaultItem>(path.to_str().unwrap()).unwrap_err();
        assert_eq!(io_kind(error.as_ref()), io::ErrorKind::NotFound);
        for json in ["{", "{}", r#"{"capacity":0,"slots":[{"item_byte":11}]}"#] {
            fs::write(&path, json).unwrap();
            let error = load_inventory::<DefaultItem>(path.to_str().unwrap()).unwrap_err();
            assert!(error.downcast_ref::<serde_json::Error>().is_some());
        }
        for json in [
            r#"{"capacity":2,"slots":[null]}"#,
            r#"{"capacity":0,"slots":[null]}"#,
            r#"{"capacity":2,"slots":[{"item_byte":11,"count":4294967295},{"item_byte":11,"count":1}]}"#,
        ] {
            fs::write(&path, json).unwrap();
            let error = load_inventory::<DefaultItem>(path.to_str().unwrap()).unwrap_err();
            assert_eq!(io_kind(error.as_ref()), io::ErrorKind::InvalidData);
        }
    }

    #[test]
    fn load_normalizes_zero_unknown_and_default_without_repacking() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("inventory.json");
        fs::write(
            &path,
            r#"{"capacity":7,"slots":[null,{"item_byte":11,"count":0},{"item_byte":255,"count":99},{"item_byte":0,"count":2},{"item_byte":11,"count":4294967294},null,{"item_byte":11,"count":1}]}"#,
        ).unwrap();
        let inventory = load_inventory::<DefaultItem>(path.to_str().unwrap()).unwrap();
        assert_eq!(inventory.capacity(), 7);
        assert!(inventory.slots()[..4].iter().all(Option::is_none));
        assert_eq!(inventory.slots()[4].as_ref().unwrap().count, u32::MAX - 1);
        assert!(inventory.slots()[5].is_none());
        assert_eq!(inventory.slots()[6].as_ref().unwrap().count, 1);
        assert_eq!(inventory.count_of(DefaultItem::IronOre), u32::MAX);
    }

    #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Debug)]
    enum TestItem {
        #[default]
        DefaultSentinel,
        EmptyAlias,
        Live,
    }

    impl ItemType for TestItem {
        fn name(&self) -> &'static str {
            "test"
        }
        fn color(&self) -> [f32; 4] {
            [1.0; 4]
        }
        fn to_byte(&self) -> u8 {
            *self as u8
        }
        fn from_byte(byte: u8) -> Self {
            match byte {
                1 => Self::EmptyAlias,
                2 => Self::Live,
                _ => Self::DefaultSentinel,
            }
        }
        fn is_empty(&self) -> bool {
            *self == Self::EmptyAlias
        }
    }

    #[test]
    fn load_checks_default_equality_and_nondefault_empty_independently() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("inventory.json");
        fs::write(&path, r#"{"capacity":3,"slots":[{"item_byte":0,"count":1},{"item_byte":1,"count":1},{"item_byte":2,"count":1}]}"#).unwrap();
        let inventory = load_inventory::<TestItem>(path.to_str().unwrap()).unwrap();
        assert!(inventory.slots()[0].is_none());
        assert!(inventory.slots()[1].is_none());
        assert_eq!(inventory.slots()[2].as_ref().unwrap().item, TestItem::Live);
        let invalid = inventory_of(vec![Some(InventorySlot {
            item: TestItem::EmptyAlias,
            count: 1,
        })]);
        let old = fs::read(&path).unwrap();
        let error = save_inventory(&invalid, path.to_str().unwrap()).unwrap_err();
        assert_eq!(io_kind(error.as_ref()), io::ErrorKind::InvalidInput);
        assert_eq!(fs::read(path).unwrap(), old);
    }

    #[test]
    fn read_only_and_directory_targets_are_rejected_unchanged() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("readonly.json");
        fs::write(&path, b"old").unwrap();
        let original = fs::metadata(&path).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();
        let result = save_inventory(&sample(2), path.to_str().unwrap());
        let bytes = fs::read(&path).unwrap();
        // Restore before assertions so tempdir cleanup also works on Windows.
        fs::set_permissions(&path, original).unwrap();
        assert_eq!(
            io_kind(result.unwrap_err().as_ref()),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(bytes, b"old");
        let result = save_inventory(&sample(2), directory.path().to_str().unwrap());
        assert_eq!(
            io_kind(result.unwrap_err().as_ref()),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(entries(directory.path()), vec![path]);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_save_gets_default_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let reference = directory.path().join("reference.json");
        fs::write(&reference, b"{}").unwrap();
        let path = directory.path().join("new.json");
        save_inventory(&sample(1), path.to_str().unwrap()).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), mode(&reference));
    }

    #[cfg(unix)]
    #[test]
    fn unix_socket_and_hardlinks_are_rejected_unchanged() {
        use std::os::unix::net::UnixListener;
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("socket");
        match UnixListener::bind(&socket) {
            Ok(_listener) => {
                let error = save_inventory(&sample(1), socket.to_str().unwrap()).unwrap_err();
                assert_eq!(io_kind(error.as_ref()), io::ErrorKind::InvalidInput);
            }
            // Sandboxed CI environments can deny AF_UNIX socket creation before the
            // persistence code runs. Keep the hard-link coverage below regardless.
            Err(error)
                if error.kind() == io::ErrorKind::PermissionDenied
                    || matches!(error.raw_os_error(), Some(1 | 13)) =>
            {
                eprintln!(
                    "skipping Unix-socket rejection assertion: environment denied socket creation: {error}"
                );
            }
            Err(error) => panic!("Unix socket creation failed unexpectedly: {error}"),
        }
        let path = directory.path().join("inventory.json");
        let alias = directory.path().join("alias.json");
        fs::write(&path, b"old").unwrap();
        fs::hard_link(&path, &alias).unwrap();
        let before = entries(directory.path());
        for target in [&path, &alias] {
            let error = save_inventory(&sample(1), target.to_str().unwrap()).unwrap_err();
            assert_eq!(io_kind(error.as_ref()), io::ErrorKind::InvalidInput);
            assert_eq!(fs::read(&path).unwrap(), b"old");
            assert_eq!(fs::read(&alias).unwrap(), b"old");
            assert_eq!(entries(directory.path()), before);
        }
    }

    #[cfg(any(unix, windows))]
    fn symlink_file(target: &Path, link: &Path) -> io::Result<()> {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link)
        }
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_file(target, link)
        }
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn final_symlink_is_preserved_and_the_target_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let targets = directory.path().join("targets");
        let links = directory.path().join("links");
        fs::create_dir(&targets).unwrap();
        fs::create_dir(&links).unwrap();
        let target = targets.join("inventory.json");
        let link = links.join("save.json");
        fs::write(&target, b"old").unwrap();
        let relative_target = Path::new("../targets/inventory.json");
        if let Err(error) = symlink_file(relative_target, &link) {
            #[cfg(windows)]
            if error.kind() == io::ErrorKind::PermissionDenied {
                eprintln!(
                    "symlink test requires Windows Developer Mode or symlink privilege: {error}"
                );
                return;
            }
            panic!("symlink creation failed: {error}");
        }
        let inventory = sample(9);
        save_inventory(&inventory, link.to_str().unwrap()).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_link(&link).unwrap(), relative_target);
        assert_layout(
            &load_inventory::<DefaultItem>(link.to_str().unwrap()).unwrap(),
            &inventory,
        );
        assert_eq!(entries(&targets), vec![target]);
        assert_eq!(entries(&links), vec![link]);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn dangling_symlink_is_not_replaced_or_followed_into_new_file() {
        let directory = tempfile::tempdir().unwrap();
        let link = directory.path().join("dangling.json");
        let missing = directory.path().join("missing.json");
        if let Err(error) = symlink_file(Path::new("missing.json"), &link) {
            #[cfg(windows)]
            if error.kind() == io::ErrorKind::PermissionDenied {
                eprintln!(
                    "symlink test requires Windows Developer Mode or symlink privilege: {error}"
                );
                return;
            }
            panic!("symlink creation failed: {error}");
        }
        assert!(save_inventory(&sample(1), link.to_str().unwrap()).is_err());
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("missing.json"));
        assert!(!missing.exists());
        assert_eq!(entries(directory.path()), vec![link]);
    }

    #[test]
    fn concurrent_writers_leave_one_whole_snapshot_and_no_temps() {
        use std::sync::{Arc, Barrier};
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("inventory.json");
        save_inventory(&sample(1), path.to_str().unwrap()).unwrap();
        let barrier = Arc::new(Barrier::new(8));
        let writers: Vec<_> = (2..10)
            .map(|count| {
                let path = path.clone();
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    save_inventory(&sample(count), path.to_str().unwrap()).unwrap();
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        let loaded = load_inventory::<DefaultItem>(path.to_str().unwrap()).unwrap();
        let count = loaded.slots()[1].as_ref().unwrap().count;
        assert!((2..10).contains(&count));
        assert_layout(&loaded, &sample(count));
        assert_eq!(entries(directory.path()), vec![path]);
    }
}

#[cfg(test)]
mod player_inventory_tests {
    use super::*;
    use crate::items::{DefaultItem, HotbarLayout, PlayerInventory};

    fn stack(item: DefaultItem, count: u32) -> InventorySlot<DefaultItem> {
        InventorySlot { item, count }
    }

    fn legacy_json(slots: &[Option<(DefaultItem, u32)>]) -> String {
        let slots: Vec<_> = slots
            .iter()
            .map(|slot| {
                slot.map(|(item, count)| SlotDto {
                    item_byte: item.to_byte(),
                    count,
                })
            })
            .collect();
        serde_json::to_string(&InventoryDto {
            capacity: slots.len(),
            slots,
        })
        .unwrap()
    }

    #[test]
    fn player_inventory_round_trip_keeps_every_place() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("player.json");
        let mut inventory = PlayerInventory::<DefaultItem>::new();
        inventory
            .set_hotbar_slot(0, Some(stack(DefaultItem::Dirt, 12)))
            .unwrap();
        inventory
            .set_hotbar_slot(4, Some(stack(DefaultItem::IronPickaxe, 1)))
            .unwrap();
        inventory
            .set_equipment(Some(stack(DefaultItem::Snowball, 2)))
            .unwrap();
        save_player_inventory(&inventory, path.to_str().unwrap()).unwrap();

        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["format"], 2);
        assert_eq!(json["hotbar"].as_array().unwrap().len(), 9);
        assert_eq!(json["equipment"]["count"], 2);

        let loaded =
            load_player_inventory::<DefaultItem>(path.to_str().unwrap(), &HotbarLayout::default())
                .unwrap();
        assert_eq!(loaded.inventory, inventory);
        assert!(loaded.overflow.is_empty());
    }

    #[test]
    fn an_old_36_slot_file_fills_the_hotbar_and_keeps_the_first_places() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("old.json");
        let mut slots = vec![None; 36];
        slots[0] = Some((DefaultItem::Dirt, 3));
        slots[1] = Some((DefaultItem::Wood, 4));
        slots[20] = Some((DefaultItem::Coal, 5));
        fs::write(&path, legacy_json(&slots)).unwrap();

        let loaded =
            load_player_inventory::<DefaultItem>(path.to_str().unwrap(), &HotbarLayout::default())
                .unwrap();
        let hotbar = loaded.inventory.hotbar();
        assert_eq!(hotbar.capacity(), 9);
        assert_eq!(hotbar.slot(0), Some(&stack(DefaultItem::Dirt, 3)));
        assert_eq!(hotbar.slot(1), Some(&stack(DefaultItem::Wood, 4)));
        assert_eq!(hotbar.count_of(DefaultItem::Coal), 5);
        assert!(loaded.inventory.equipment().is_none());
        assert!(loaded.overflow.is_empty());
    }

    #[test]
    fn stacks_that_do_not_fit_are_returned_as_overflow() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("old.json");
        let items = [
            DefaultItem::Cobblestone,
            DefaultItem::IronOre,
            DefaultItem::Log,
            DefaultItem::IronIngot,
            DefaultItem::Dirt,
            DefaultItem::Sand,
            DefaultItem::Wood,
            DefaultItem::Gravel,
            DefaultItem::Snow,
            DefaultItem::Coal,
            DefaultItem::Planks,
            DefaultItem::Brick,
        ];
        let slots: Vec<_> = items.iter().map(|&item| Some((item, 2))).collect();
        fs::write(&path, legacy_json(&slots)).unwrap();

        let loaded =
            load_player_inventory::<DefaultItem>(path.to_str().unwrap(), &HotbarLayout::default())
                .unwrap();
        for (index, item) in items[..9].iter().enumerate() {
            assert_eq!(loaded.inventory.hotbar_slot(index), Some(&stack(*item, 2)));
        }
        assert_eq!(
            loaded.overflow,
            items[9..]
                .iter()
                .map(|&item| stack(item, 2))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_layout_change_moves_stacks_without_losing_any() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("player.json");
        let mut inventory =
            PlayerInventory::<DefaultItem>::with_layout(&HotbarLayout::with_hotbar_slots(14));
        inventory
            .set_hotbar_slot(12, Some(stack(DefaultItem::Sand, 6)))
            .unwrap();
        inventory
            .set_hotbar_slot(2, Some(stack(DefaultItem::Sand, 1)))
            .unwrap();
        save_player_inventory(&inventory, path.to_str().unwrap()).unwrap();

        let loaded =
            load_player_inventory::<DefaultItem>(path.to_str().unwrap(), &HotbarLayout::default())
                .unwrap();
        assert_eq!(loaded.inventory.hotbar().capacity(), 9);
        assert_eq!(loaded.inventory.count_of(DefaultItem::Sand), 7);
        assert!(loaded.overflow.is_empty());
    }

    #[test]
    fn unknown_format_and_invalid_stacks_are_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("player.json");
        let byte = DefaultItem::Dirt.to_byte();
        for json in [
            r#"{"format":3,"hotbar":[],"equipment":null}"#.to_string(),
            format!(
                r#"{{"format":2,"hotbar":[{{"item_byte":{byte},"count":4294967295}},{{"item_byte":{byte},"count":1}}],"equipment":null}}"#
            ),
            r#"{"capacity":2,"slots":[null]}"#.to_string(),
        ] {
            fs::write(&path, &json).unwrap();
            let error = load_player_inventory::<DefaultItem>(
                path.to_str().unwrap(),
                &HotbarLayout::default(),
            )
            .unwrap_err();
            assert_eq!(
                error.downcast_ref::<io::Error>().map(io::Error::kind),
                Some(io::ErrorKind::InvalidData),
                "{json}"
            );
        }
    }
}
