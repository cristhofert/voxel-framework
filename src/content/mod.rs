//! Author-defined content registries for voxel games.
//!
//! `content` is the first gameplay-definition layer in `voxel-framework`.
//! It does **not** ship a game preset and it does not impose a closed taxonomy
//! of block categories. Instead, it gives the game author a Bevy resource where
//! block definitions can be registered, queried, tagged, and annotated with
//! custom attributes.
//!
//! The technical contracts that drive engine systems such as meshing,
//! rendering, and collision come from the [`VoxelType`] implementation;
//! [`BlockEngineProperties`] shows them for each definition. Everything else —
//! gameplay categories, hardness semantics, factions, rarity, economy values,
//! magic conductivity, oxygen rules, and so on — belongs to game-authored
//! [`ContentValue`] attributes or author-defined tags.
//!
//! # Example
//!
//! ```rust
//! use bevy::prelude::*;
//! use voxel_framework::content::{
//!     BlockDefinition, BlockRegistry, ContentValue, VoxelContentPlugin,
//! };
//! use voxel_framework::voxel::DefaultTerrainVoxel;
//!
//! fn register_blocks(mut blocks: ResMut<BlockRegistry<DefaultTerrainVoxel>>) {
//!     blocks
//!         .register(
//!             BlockDefinition::new("moon_regolith", DefaultTerrainVoxel::Sand)
//!                 .named("Moon Regolith")
//!                 .tag("terrain")
//!                 .attribute("hardness", 0.8)
//!                 .attribute("dusty", true)
//!                 .attribute("drops", ContentValue::strings(["moon_regolith"])),
//!         )
//!         .expect("block id and voxel value should be unique");
//! }
//!
//! App::new()
//!     .add_plugins(MinimalPlugins)
//!     .add_plugins(VoxelContentPlugin::<DefaultTerrainVoxel>::new())
//!     .add_systems(Startup, register_blocks);
//! ```

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::hash::Hash;
use std::marker::PhantomData;

use bevy::prelude::{App, Plugin, Resource};
use serde::{Deserialize, Serialize};

#[cfg(feature = "items")]
use crate::items::{DefaultItem, ItemType};
use crate::voxel::{DefaultVoxel, VoxelType};

/// Stable identifier for author-defined content.
///
/// `ContentId` is intentionally just a string newtype. The framework does not
/// prescribe a namespace scheme; game authors can use simple ids
/// (`"stone"`) or namespaced ids (`"my_game:stone"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContentId(String);

impl ContentId {
    /// Creates a new content id from any string-like value.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Returns the raw id string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ContentId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for ContentId {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl AsRef<str> for ContentId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Author-defined attribute value attached to content definitions.
///
/// This type is deliberately broad but small. Use it for gameplay metadata
/// that the framework should store and expose without interpreting globally.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ContentValue {
    /// Boolean flag, e.g. `flammable = true`.
    Bool(bool),
    /// Signed integer, e.g. `fuel_value = 20`.
    Integer(i64),
    /// Floating-point number, e.g. `hardness = 1.25`.
    Float(f64),
    /// Text value, e.g. `required_tool = "pickaxe"`.
    Text(String),
    /// Ordered list of text values, e.g. drops, groups, or recipe ids.
    TextList(Vec<String>),
    /// Ordered list of numeric values.
    NumberList(Vec<f64>),
    /// RGBA color represented as four linear floats.
    Color([f32; 4]),
}

impl ContentValue {
    /// Convenience constructor for string lists.
    pub fn strings(values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::TextList(values.into_iter().map(Into::into).collect())
    }

    /// Returns this value as a boolean when it stores one.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns this value as a signed integer when it stores one.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns this value as a float when it stores one.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns this value as a number when it stores an integer or float.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Integer(value) => Some(*value as f64),
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns this value as text when it stores text.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value.as_str()),
            _ => None,
        }
    }

    /// Returns this value as a text list when it stores one.
    pub fn as_text_list(&self) -> Option<&[String]> {
        match self {
            Self::TextList(value) => Some(value.as_slice()),
            _ => None,
        }
    }

    /// Returns this value as a number list when it stores one.
    pub fn as_number_list(&self) -> Option<&[f64]> {
        match self {
            Self::NumberList(value) => Some(value.as_slice()),
            _ => None,
        }
    }

    /// Returns this value as an RGBA color when it stores one.
    pub fn as_color(&self) -> Option<[f32; 4]> {
        match self {
            Self::Color(value) => Some(*value),
            _ => None,
        }
    }
}

impl From<bool> for ContentValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for ContentValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<i32> for ContentValue {
    fn from(value: i32) -> Self {
        Self::Integer(value.into())
    }
}

impl From<u32> for ContentValue {
    fn from(value: u32) -> Self {
        Self::Integer(value.into())
    }
}

impl From<f32> for ContentValue {
    fn from(value: f32) -> Self {
        Self::Float(value.into())
    }
}

impl From<f64> for ContentValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<&str> for ContentValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for ContentValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<[f32; 4]> for ContentValue {
    fn from(value: [f32; 4]) -> Self {
        Self::Color(value)
    }
}

/// Engine-facing block contracts derived from a voxel value.
///
/// These are not gameplay categories. They are the technical facts that
/// rendering, meshing, collision and visibility read from [`VoxelType`],
/// shown as one value for inspection and snapshots; editing a copy changes
/// nothing in the engine. Game-specific meaning belongs in [`BlockDefinition::attributes`]
/// and [`BlockDefinition::tags`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BlockEngineProperties {
    /// Whether this block should emit voxel mesh geometry.
    pub emits_mesh: bool,
    /// Whether this block participates in collision queries.
    pub collidable: bool,
    /// Visibility/occlusion hint in the range `0.0..=1.0`.
    pub opacity: f32,
    /// Default RGBA color.
    pub color: [f32; 4],
    /// Texture-array layer for each face: +Y, -Y, +X, -X, +Z, -Z.
    pub texture_layers: [u32; 6],
}

impl BlockEngineProperties {
    /// Derives engine properties from an existing [`VoxelType`] value.
    pub fn from_voxel<V: VoxelType>(voxel: V) -> Self {
        Self {
            emits_mesh: voxel.is_solid(),
            collidable: voxel.is_solid(),
            opacity: voxel.alpha(),
            color: voxel.color(),
            texture_layers: [
                voxel.texture_layer(0),
                voxel.texture_layer(1),
                voxel.texture_layer(2),
                voxel.texture_layer(3),
                voxel.texture_layer(4),
                voxel.texture_layer(5),
            ],
        }
    }
}

/// Author-defined block content associated with a concrete voxel value.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockDefinition<V: VoxelType> {
    id: ContentId,
    voxel: V,
    display_name: String,
    hardness: f32,
    mining_level: u8,
    attributes: HashMap<String, ContentValue>,
    tags: HashSet<String>,
}

/// Serializable snapshot of one author-defined block.
///
/// Snapshots are meant for tooling, documentation, save manifests, and AI
/// inspection. They intentionally store the concrete voxel as its stable byte
/// instead of requiring the voxel enum itself to implement `Serialize`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockContentSnapshot {
    /// Stable author-defined id.
    pub id: ContentId,
    /// Display name intended for UI/docs.
    pub display_name: String,
    /// Stable byte returned by [`VoxelType::to_byte`].
    pub voxel_byte: u8,
    /// Engine-facing technical properties.
    pub engine: BlockEngineProperties,
    /// Break time multiplier; `0.0` means unbreakable.
    pub hardness: f32,
    /// Minimum tool level that can break the block.
    pub mining_level: u8,
    /// Author-defined attributes in deterministic key order.
    pub attributes: BTreeMap<String, ContentValue>,
    /// Author-defined tags in deterministic lexical order.
    pub tags: Vec<String>,
}

/// Hardness of a voxel that has no [`BlockDefinition`], and of a definition
/// that does not set one.
pub const DEFAULT_HARDNESS: f32 = 1.0;

/// Mining level of a voxel that has no [`BlockDefinition`], and of a
/// definition that does not set one: any tool, or none, can break it.
pub const DEFAULT_MINING_LEVEL: u8 = 0;

impl<V: VoxelType> BlockDefinition<V> {
    /// Creates a block definition for the given id and voxel value.
    pub fn new(id: impl Into<ContentId>, voxel: V) -> Self {
        Self {
            id: id.into(),
            voxel,
            display_name: voxel.name().to_owned(),
            hardness: DEFAULT_HARDNESS,
            mining_level: DEFAULT_MINING_LEVEL,
            attributes: HashMap::new(),
            tags: HashSet::new(),
        }
    }

    /// Sets the hardness: the mining break time is
    /// [`MiningConfig::break_time`](crate::interaction::MiningConfig::break_time)
    /// times this value, and `0.0` makes the block unbreakable.
    ///
    /// Negative values become `0.0`; values that are not finite keep the
    /// default ([`DEFAULT_HARDNESS`]).
    pub fn hardness(mut self, hardness: f32) -> Self {
        self.hardness = if hardness.is_finite() {
            hardness.max(0.0)
        } else {
            DEFAULT_HARDNESS
        };
        self
    }

    /// Returns the hardness. Default: [`DEFAULT_HARDNESS`].
    pub fn hardness_value(&self) -> f32 {
        self.hardness
    }

    /// Sets the minimum tool level that can break the block.
    pub fn mining_level(mut self, level: u8) -> Self {
        self.mining_level = level;
        self
    }

    /// Returns the minimum tool level that can break the block.
    /// Default: [`DEFAULT_MINING_LEVEL`].
    pub fn mining_level_value(&self) -> u8 {
        self.mining_level
    }

    /// Returns the stable author-defined id.
    pub fn id(&self) -> &ContentId {
        &self.id
    }

    /// Returns the voxel value this definition describes.
    pub fn voxel(&self) -> V {
        self.voxel
    }

    /// Returns the display name intended for UI/docs.
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    /// Replaces the display name.
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.display_name = name.into();
        self
    }

    /// Returns the engine-facing technical properties of the voxel value,
    /// as [`BlockEngineProperties::from_voxel`] derives them.
    ///
    /// They are a read-only view of the [`VoxelType`] implementation, which
    /// is what meshing, collision and rendering read. To change how a block
    /// is drawn or collides, change its `VoxelType`.
    pub fn engine(&self) -> BlockEngineProperties {
        BlockEngineProperties::from_voxel(self.voxel)
    }

    /// Adds or replaces an author-defined gameplay attribute.
    pub fn attribute(mut self, key: impl Into<String>, value: impl Into<ContentValue>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    /// Adds an author-defined tag.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    /// Returns a gameplay attribute by key.
    pub fn get_attribute(&self, key: &str) -> Option<&ContentValue> {
        self.attributes.get(key)
    }

    /// Returns a boolean gameplay attribute by key.
    pub fn bool_attribute(&self, key: &str) -> Option<bool> {
        self.get_attribute(key).and_then(ContentValue::as_bool)
    }

    /// Returns an integer gameplay attribute by key.
    pub fn integer_attribute(&self, key: &str) -> Option<i64> {
        self.get_attribute(key).and_then(ContentValue::as_i64)
    }

    /// Returns a numeric gameplay attribute by key.
    ///
    /// Both integer and float attributes are accepted.
    pub fn number_attribute(&self, key: &str) -> Option<f64> {
        self.get_attribute(key).and_then(ContentValue::as_number)
    }

    /// Returns a text gameplay attribute by key.
    pub fn text_attribute(&self, key: &str) -> Option<&str> {
        self.get_attribute(key).and_then(ContentValue::as_str)
    }

    /// Returns a text-list gameplay attribute by key.
    pub fn text_list_attribute(&self, key: &str) -> Option<&[String]> {
        self.get_attribute(key).and_then(ContentValue::as_text_list)
    }

    /// Returns a number-list gameplay attribute by key.
    pub fn number_list_attribute(&self, key: &str) -> Option<&[f64]> {
        self.get_attribute(key)
            .and_then(ContentValue::as_number_list)
    }

    /// Returns a color gameplay attribute by key.
    pub fn color_attribute(&self, key: &str) -> Option<[f32; 4]> {
        self.get_attribute(key).and_then(ContentValue::as_color)
    }

    /// Returns all gameplay attributes.
    pub fn attributes(&self) -> &HashMap<String, ContentValue> {
        &self.attributes
    }

    /// Returns true when the author-defined tag exists.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(tag)
    }

    /// Returns all author-defined tags.
    pub fn tags(&self) -> &HashSet<String> {
        &self.tags
    }

    /// Creates a serializable, deterministic snapshot of this block definition.
    pub fn snapshot(&self) -> BlockContentSnapshot {
        BlockContentSnapshot {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            voxel_byte: self.voxel.to_byte(),
            engine: self.engine(),
            hardness: self.hardness,
            mining_level: self.mining_level,
            attributes: ordered_attributes(&self.attributes),
            tags: ordered_tags(&self.tags),
        }
    }
}

/// Errors returned by [`BlockRegistry::register`].
#[derive(Debug, Clone, PartialEq)]
pub enum ContentRegistryError<V: VoxelType> {
    /// A block with the same id already exists.
    DuplicateId { id: ContentId },
    /// The voxel value is already associated with a different block id.
    DuplicateVoxel { voxel: V, existing_id: ContentId },
    /// No block exists for the requested id.
    MissingId { id: ContentId },
}

impl<V: VoxelType + fmt::Debug> fmt::Display for ContentRegistryError<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId { id } => {
                write!(f, "content id `{id}` is already registered")
            }
            Self::DuplicateVoxel { voxel, existing_id } => {
                write!(
                    f,
                    "voxel value `{voxel:?}` is already registered as `{existing_id}`"
                )
            }
            Self::MissingId { id } => {
                write!(f, "content id `{id}` is not registered")
            }
        }
    }
}

impl<V: VoxelType + fmt::Debug> std::error::Error for ContentRegistryError<V> {}

/// Registry of author-defined block content.
///
/// The registry is intentionally a plain Bevy resource. Add
/// [`VoxelContentPlugin`] to initialize it, then populate it from startup
/// systems or your own setup code.
#[derive(Debug, Clone, Resource)]
pub struct BlockRegistry<V: VoxelType> {
    blocks_by_id: HashMap<ContentId, BlockDefinition<V>>,
    ids_by_voxel: HashMap<V, ContentId>,
}

impl<V: VoxelType> Default for BlockRegistry<V> {
    fn default() -> Self {
        Self {
            blocks_by_id: HashMap::new(),
            ids_by_voxel: HashMap::new(),
        }
    }
}

impl<V: VoxelType> BlockRegistry<V> {
    /// Registers a new block definition.
    ///
    /// Use [`BlockRegistry::insert_or_replace`] when your setup intentionally
    /// overwrites an existing definition.
    pub fn register(
        &mut self,
        definition: BlockDefinition<V>,
    ) -> Result<(), ContentRegistryError<V>> {
        if self.blocks_by_id.contains_key(definition.id()) {
            return Err(ContentRegistryError::DuplicateId {
                id: definition.id().clone(),
            });
        }

        if let Some(existing_id) = self.ids_by_voxel.get(&definition.voxel()) {
            return Err(ContentRegistryError::DuplicateVoxel {
                voxel: definition.voxel(),
                existing_id: existing_id.clone(),
            });
        }

        self.ids_by_voxel
            .insert(definition.voxel(), definition.id().clone());
        self.blocks_by_id
            .insert(definition.id().clone(), definition);
        Ok(())
    }

    /// Inserts a definition, replacing any previous definition for the same id
    /// or voxel value.
    pub fn insert_or_replace(&mut self, definition: BlockDefinition<V>) {
        if let Some(old) = self.blocks_by_id.remove(definition.id()) {
            self.ids_by_voxel.remove(&old.voxel());
        }
        if let Some(old_id) = self.ids_by_voxel.remove(&definition.voxel()) {
            self.blocks_by_id.remove(&old_id);
        }

        self.ids_by_voxel
            .insert(definition.voxel(), definition.id().clone());
        self.blocks_by_id
            .insert(definition.id().clone(), definition);
    }

    /// Returns a definition by content id.
    pub fn get(&self, id: impl AsRef<str>) -> Option<&BlockDefinition<V>> {
        let id = ContentId::new(id.as_ref());
        self.blocks_by_id.get(&id)
    }

    /// Returns a definition by id or an explicit error.
    pub fn require(
        &self,
        id: impl AsRef<str>,
    ) -> Result<&BlockDefinition<V>, ContentRegistryError<V>> {
        let id = ContentId::new(id.as_ref());
        self.blocks_by_id
            .get(&id)
            .ok_or(ContentRegistryError::MissingId { id })
    }

    /// Returns a definition by voxel value.
    pub fn get_by_voxel(&self, voxel: V) -> Option<&BlockDefinition<V>> {
        self.ids_by_voxel
            .get(&voxel)
            .and_then(|id| self.blocks_by_id.get(id))
    }

    /// Returns the hardness of `voxel`: that of its definition, or
    /// [`DEFAULT_HARDNESS`] when it has none.
    pub fn hardness_of(&self, voxel: V) -> f32 {
        self.get_by_voxel(voxel)
            .map_or(DEFAULT_HARDNESS, BlockDefinition::hardness_value)
    }

    /// Returns the minimum tool level that can break `voxel`: that of its
    /// definition, or [`DEFAULT_MINING_LEVEL`] when it has none.
    pub fn mining_level_of(&self, voxel: V) -> u8 {
        self.get_by_voxel(voxel)
            .map_or(DEFAULT_MINING_LEVEL, BlockDefinition::mining_level_value)
    }

    /// Returns true if an id exists.
    pub fn contains_id(&self, id: impl AsRef<str>) -> bool {
        self.get(id).is_some()
    }

    /// Number of registered block definitions.
    pub fn len(&self) -> usize {
        self.blocks_by_id.len()
    }

    /// Returns true when no definitions are registered.
    pub fn is_empty(&self) -> bool {
        self.blocks_by_id.is_empty()
    }

    /// Iterates definitions in unspecified hash-map order.
    pub fn iter(&self) -> impl Iterator<Item = &BlockDefinition<V>> {
        self.blocks_by_id.values()
    }

    /// Returns deterministic serializable snapshots of all registered blocks.
    pub fn snapshot(&self) -> Vec<BlockContentSnapshot> {
        let mut blocks: Vec<_> = self.iter().map(BlockDefinition::snapshot).collect();
        blocks.sort_by(|left, right| left.id.as_str().cmp(right.id.as_str()));
        blocks
    }
}

// ─── Item content ────────────────────────────────────────────────────────────

/// Author-defined item content associated with a concrete item value.
///
/// Available when the `items` feature is enabled. Like blocks, item
/// definitions are data: the framework stores identity, display information,
/// tags, and arbitrary attributes without imposing game-specific semantics.
#[cfg(feature = "items")]
#[derive(Debug, Clone, PartialEq)]
pub struct ItemDefinition<I: ItemType> {
    id: ContentId,
    item: I,
    display_name: String,
    color: [f32; 4],
    tool_level: u8,
    tool_speed: f32,
    places: Option<u8>,
    attributes: HashMap<String, ContentValue>,
    tags: HashSet<String>,
}

/// Serializable snapshot of one author-defined item.
#[cfg(feature = "items")]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemContentSnapshot {
    /// Stable author-defined id.
    pub id: ContentId,
    /// Display name intended for UI/docs.
    pub display_name: String,
    /// Stable byte returned by [`ItemType::to_byte`].
    pub item_byte: u8,
    /// Fallback display color.
    pub color: [f32; 4],
    /// Tool level: blocks up to this mining level can be broken with it.
    pub tool_level: u8,
    /// Tool speed: the break time is divided by it.
    pub tool_speed: f32,
    /// Byte of the voxel the item places, if it places one.
    pub places_voxel_byte: Option<u8>,
    /// Author-defined attributes in deterministic key order.
    pub attributes: BTreeMap<String, ContentValue>,
    /// Author-defined tags in deterministic lexical order.
    pub tags: Vec<String>,
}

#[cfg(feature = "items")]
impl<I: ItemType> ItemDefinition<I> {
    /// Creates an item definition for the given id and item value.
    pub fn new(id: impl Into<ContentId>, item: I) -> Self {
        Self {
            id: id.into(),
            item,
            display_name: item.name().to_owned(),
            color: item.color(),
            tool_level: 0,
            tool_speed: 1.0,
            places: None,
            attributes: HashMap::new(),
            tags: HashSet::new(),
        }
    }

    /// Makes the item a mining tool: it breaks blocks whose mining level is
    /// at most `level`, and divides the break time by `speed`.
    ///
    /// A speed that is not finite or not positive keeps `1.0`.
    pub fn tool(mut self, level: u8, speed: f32) -> Self {
        self.tool_level = level;
        self.tool_speed = if speed.is_finite() && speed > 0.0 {
            speed
        } else {
            1.0
        };
        self
    }

    /// Returns the tool level. Default: `0` (a bare hand).
    pub fn tool_level(&self) -> u8 {
        self.tool_level
    }

    /// Returns the tool speed. Default: `1.0`.
    pub fn tool_speed(&self) -> f32 {
        self.tool_speed
    }

    /// Makes the item place `voxel`: [`crate::interaction::PlacementInputPlugin`]
    /// puts it in the world and consumes one item. Air means the item places
    /// nothing.
    ///
    /// The definition keeps the voxel's byte ([`VoxelType::to_byte`]), so the
    /// item registry does not depend on the voxel type; read it back with
    /// [`ItemDefinition::placed_voxel`] or [`ItemRegistry::voxel_for`].
    pub fn places<V: VoxelType>(mut self, voxel: V) -> Self {
        self.places = (voxel != V::air()).then(|| voxel.to_byte());
        self
    }

    /// Returns the voxel the item places, or `None` when it places none.
    /// `V` must be the voxel type given to [`ItemDefinition::places`].
    pub fn placed_voxel<V: VoxelType>(&self) -> Option<V> {
        self.places
            .map(V::from_byte)
            .filter(|voxel| *voxel != V::air())
    }

    /// Returns the stable author-defined id.
    pub fn id(&self) -> &ContentId {
        &self.id
    }

    /// Returns the item value this definition describes.
    pub fn item(&self) -> I {
        self.item
    }

    /// Returns the display name intended for UI/docs.
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    /// Replaces the display name.
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.display_name = name.into();
        self
    }

    /// Returns the fallback display color.
    pub fn color(&self) -> [f32; 4] {
        self.color
    }

    /// Replaces the fallback display color.
    pub fn color_override(mut self, color: [f32; 4]) -> Self {
        self.color = color;
        self
    }

    /// Adds or replaces an author-defined gameplay attribute.
    pub fn attribute(mut self, key: impl Into<String>, value: impl Into<ContentValue>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    /// Adds an author-defined tag.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    /// Returns a gameplay attribute by key.
    pub fn get_attribute(&self, key: &str) -> Option<&ContentValue> {
        self.attributes.get(key)
    }

    /// Returns a boolean gameplay attribute by key.
    pub fn bool_attribute(&self, key: &str) -> Option<bool> {
        self.get_attribute(key).and_then(ContentValue::as_bool)
    }

    /// Returns an integer gameplay attribute by key.
    pub fn integer_attribute(&self, key: &str) -> Option<i64> {
        self.get_attribute(key).and_then(ContentValue::as_i64)
    }

    /// Returns a numeric gameplay attribute by key.
    ///
    /// Both integer and float attributes are accepted.
    pub fn number_attribute(&self, key: &str) -> Option<f64> {
        self.get_attribute(key).and_then(ContentValue::as_number)
    }

    /// Returns a text gameplay attribute by key.
    pub fn text_attribute(&self, key: &str) -> Option<&str> {
        self.get_attribute(key).and_then(ContentValue::as_str)
    }

    /// Returns a text-list gameplay attribute by key.
    pub fn text_list_attribute(&self, key: &str) -> Option<&[String]> {
        self.get_attribute(key).and_then(ContentValue::as_text_list)
    }

    /// Returns a number-list gameplay attribute by key.
    pub fn number_list_attribute(&self, key: &str) -> Option<&[f64]> {
        self.get_attribute(key)
            .and_then(ContentValue::as_number_list)
    }

    /// Returns a color gameplay attribute by key.
    pub fn color_attribute(&self, key: &str) -> Option<[f32; 4]> {
        self.get_attribute(key).and_then(ContentValue::as_color)
    }

    /// Returns all gameplay attributes.
    pub fn attributes(&self) -> &HashMap<String, ContentValue> {
        &self.attributes
    }

    /// Returns true when the author-defined tag exists.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(tag)
    }

    /// Returns all author-defined tags.
    pub fn tags(&self) -> &HashSet<String> {
        &self.tags
    }

    /// Creates a serializable, deterministic snapshot of this item definition.
    pub fn snapshot(&self) -> ItemContentSnapshot {
        ItemContentSnapshot {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            item_byte: self.item.to_byte(),
            color: self.color,
            tool_level: self.tool_level,
            tool_speed: self.tool_speed,
            places_voxel_byte: self.places,
            attributes: ordered_attributes(&self.attributes),
            tags: ordered_tags(&self.tags),
        }
    }
}

/// Errors returned by [`ItemRegistry::register`].
#[cfg(feature = "items")]
#[derive(Debug, Clone, PartialEq)]
pub enum ItemRegistryError<I: ItemType> {
    /// An item with the same id already exists.
    DuplicateId { id: ContentId },
    /// The item value is already associated with a different item id.
    DuplicateItem { item: I, existing_id: ContentId },
    /// No item exists for the requested id.
    MissingId { id: ContentId },
}

#[cfg(feature = "items")]
impl<I: ItemType + fmt::Debug> fmt::Display for ItemRegistryError<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId { id } => {
                write!(f, "content id `{id}` is already registered")
            }
            Self::DuplicateItem { item, existing_id } => {
                write!(
                    f,
                    "item value `{item:?}` is already registered as `{existing_id}`"
                )
            }
            Self::MissingId { id } => {
                write!(f, "content id `{id}` is not registered")
            }
        }
    }
}

#[cfg(feature = "items")]
impl<I: ItemType + fmt::Debug> std::error::Error for ItemRegistryError<I> {}

/// Registry of author-defined item content.
#[cfg(feature = "items")]
#[derive(Debug, Clone, Resource)]
pub struct ItemRegistry<I: ItemType> {
    items_by_id: HashMap<ContentId, ItemDefinition<I>>,
    ids_by_item: HashMap<I, ContentId>,
}

#[cfg(feature = "items")]
impl<I: ItemType> Default for ItemRegistry<I> {
    fn default() -> Self {
        Self {
            items_by_id: HashMap::new(),
            ids_by_item: HashMap::new(),
        }
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> ItemRegistry<I> {
    /// Registers a new item definition.
    pub fn register(&mut self, definition: ItemDefinition<I>) -> Result<(), ItemRegistryError<I>> {
        if self.items_by_id.contains_key(definition.id()) {
            return Err(ItemRegistryError::DuplicateId {
                id: definition.id().clone(),
            });
        }

        if let Some(existing_id) = self.ids_by_item.get(&definition.item()) {
            return Err(ItemRegistryError::DuplicateItem {
                item: definition.item(),
                existing_id: existing_id.clone(),
            });
        }

        self.ids_by_item
            .insert(definition.item(), definition.id().clone());
        self.items_by_id.insert(definition.id().clone(), definition);
        Ok(())
    }

    /// Inserts a definition, replacing any previous definition for the same id
    /// or item value.
    pub fn insert_or_replace(&mut self, definition: ItemDefinition<I>) {
        if let Some(old) = self.items_by_id.remove(definition.id()) {
            self.ids_by_item.remove(&old.item());
        }
        if let Some(old_id) = self.ids_by_item.remove(&definition.item()) {
            self.items_by_id.remove(&old_id);
        }

        self.ids_by_item
            .insert(definition.item(), definition.id().clone());
        self.items_by_id.insert(definition.id().clone(), definition);
    }

    /// Returns a definition by content id.
    pub fn get(&self, id: impl AsRef<str>) -> Option<&ItemDefinition<I>> {
        let id = ContentId::new(id.as_ref());
        self.items_by_id.get(&id)
    }

    /// Returns a definition by id or an explicit error.
    pub fn require(&self, id: impl AsRef<str>) -> Result<&ItemDefinition<I>, ItemRegistryError<I>> {
        let id = ContentId::new(id.as_ref());
        self.items_by_id
            .get(&id)
            .ok_or(ItemRegistryError::MissingId { id })
    }

    /// Returns a definition by item value.
    pub fn get_by_item(&self, item: I) -> Option<&ItemDefinition<I>> {
        self.ids_by_item
            .get(&item)
            .and_then(|id| self.items_by_id.get(id))
    }

    /// Returns the tool level and speed of `item`: those of its definition,
    /// or `(0, 1.0)` (a bare hand) when it has none.
    pub fn tool_of(&self, item: I) -> (u8, f32) {
        self.get_by_item(item)
            .map_or((0, 1.0), |d| (d.tool_level, d.tool_speed))
    }

    /// Returns the voxel `item` places: that of its definition, or `None`
    /// when it has no definition or its definition places none.
    pub fn voxel_for<V: VoxelType>(&self, item: I) -> Option<V> {
        self.get_by_item(item)
            .and_then(ItemDefinition::placed_voxel)
    }

    /// Returns true if an id exists.
    pub fn contains_id(&self, id: impl AsRef<str>) -> bool {
        self.get(id).is_some()
    }

    /// Number of registered item definitions.
    pub fn len(&self) -> usize {
        self.items_by_id.len()
    }

    /// Returns true when no definitions are registered.
    pub fn is_empty(&self) -> bool {
        self.items_by_id.is_empty()
    }

    /// Iterates definitions in unspecified hash-map order.
    pub fn iter(&self) -> impl Iterator<Item = &ItemDefinition<I>> {
        self.items_by_id.values()
    }

    /// Returns deterministic serializable snapshots of all registered items.
    pub fn snapshot(&self) -> Vec<ItemContentSnapshot> {
        let mut items: Vec<_> = self.iter().map(ItemDefinition::snapshot).collect();
        items.sort_by(|left, right| left.id.as_str().cmp(right.id.as_str()));
        items
    }
}

/// Horizontal plugin that initializes author-defined item content.
///
/// This is separate from [`VoxelContentPlugin`] so item content can remain
/// generic over `I: ItemType` without turning the block registry into a
/// convenience bundle.
#[cfg(feature = "items")]
pub struct ItemContentPlugin<I: ItemType = DefaultItem> {
    _marker: PhantomData<I>,
}

#[cfg(feature = "items")]
impl<I: ItemType> ItemContentPlugin<I> {
    /// Creates a new item-content plugin for item type `I`.
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> Default for ItemContentPlugin<I> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> Plugin for ItemContentPlugin<I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<ItemRegistry<I>>();
    }
}

// ─── Drop content ────────────────────────────────────────────────────────────

/// Count range for an author-defined block drop.
#[cfg(feature = "items")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropCount {
    /// Minimum count, inclusive.
    pub min: u32,
    /// Maximum count, inclusive.
    pub max: u32,
}

#[cfg(feature = "items")]
impl DropCount {
    /// Creates a fixed-count drop.
    pub fn fixed(count: u32) -> Self {
        Self {
            min: count,
            max: count,
        }
    }

    /// Creates a drop range.
    ///
    /// The values are normalized so `range(3, 1)` becomes `1..=3` instead of
    /// panicking in game setup code.
    pub fn range(min: u32, max: u32) -> Self {
        Self {
            min: min.min(max),
            max: min.max(max),
        }
    }
}

/// Author-defined item drop attached to a block definition.
#[cfg(feature = "items")]
#[derive(Debug, Clone, PartialEq)]
pub struct BlockDropDefinition<I: ItemType> {
    item: I,
    count: DropCount,
    chance: f32,
    attributes: HashMap<String, ContentValue>,
}

/// Serializable snapshot of one author-defined block drop.
#[cfg(feature = "items")]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockDropContentSnapshot {
    /// Block id this drop is attached to.
    pub block_id: ContentId,
    /// Stable byte returned by [`ItemType::to_byte`] for the dropped item.
    pub item_byte: u8,
    /// Minimum count, inclusive.
    pub min_count: u32,
    /// Maximum count, inclusive.
    pub max_count: u32,
    /// Probability in `0.0..=1.0`.
    pub chance: f32,
    /// Author-defined attributes in deterministic key order.
    pub attributes: BTreeMap<String, ContentValue>,
}

#[cfg(feature = "items")]
impl<I: ItemType> BlockDropDefinition<I> {
    /// Creates a fixed-count guaranteed drop for an item.
    pub fn fixed(item: I, count: u32) -> Self {
        Self::new(item, DropCount::fixed(count))
    }

    /// Creates a guaranteed drop with the provided count range.
    pub fn new(item: I, count: DropCount) -> Self {
        Self {
            item,
            count,
            chance: 1.0,
            attributes: HashMap::new(),
        }
    }

    /// Returns the item value this drop produces.
    pub fn item(&self) -> I {
        self.item
    }

    /// Returns the count range.
    pub fn count(&self) -> DropCount {
        self.count
    }

    /// Returns the chance in `0.0..=1.0`.
    pub fn chance(&self) -> f32 {
        self.chance
    }

    /// Sets the chance in `0.0..=1.0`.
    pub fn with_chance(mut self, chance: f32) -> Self {
        self.chance = chance.clamp(0.0, 1.0);
        self
    }

    /// Adds or replaces an author-defined gameplay attribute.
    pub fn attribute(mut self, key: impl Into<String>, value: impl Into<ContentValue>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    /// Returns a gameplay attribute by key.
    pub fn get_attribute(&self, key: &str) -> Option<&ContentValue> {
        self.attributes.get(key)
    }

    /// Returns a boolean gameplay attribute by key.
    pub fn bool_attribute(&self, key: &str) -> Option<bool> {
        self.get_attribute(key).and_then(ContentValue::as_bool)
    }

    /// Returns an integer gameplay attribute by key.
    pub fn integer_attribute(&self, key: &str) -> Option<i64> {
        self.get_attribute(key).and_then(ContentValue::as_i64)
    }

    /// Returns a numeric gameplay attribute by key.
    ///
    /// Both integer and float attributes are accepted.
    pub fn number_attribute(&self, key: &str) -> Option<f64> {
        self.get_attribute(key).and_then(ContentValue::as_number)
    }

    /// Returns a text gameplay attribute by key.
    pub fn text_attribute(&self, key: &str) -> Option<&str> {
        self.get_attribute(key).and_then(ContentValue::as_str)
    }

    /// Returns a text-list gameplay attribute by key.
    pub fn text_list_attribute(&self, key: &str) -> Option<&[String]> {
        self.get_attribute(key).and_then(ContentValue::as_text_list)
    }

    /// Returns a number-list gameplay attribute by key.
    pub fn number_list_attribute(&self, key: &str) -> Option<&[f64]> {
        self.get_attribute(key)
            .and_then(ContentValue::as_number_list)
    }

    /// Returns a color gameplay attribute by key.
    pub fn color_attribute(&self, key: &str) -> Option<[f32; 4]> {
        self.get_attribute(key).and_then(ContentValue::as_color)
    }

    /// Returns all gameplay attributes.
    pub fn attributes(&self) -> &HashMap<String, ContentValue> {
        &self.attributes
    }

    /// Rolls this drop: `None` when the chance roll fails or the count is
    /// zero. The same `seed` and `salt` always give the same result.
    fn roll(&self, seed: u64, salt: u64) -> Option<(I, u32)> {
        if self.item.is_empty() || self.count.max == 0 || self.chance <= 0.0 {
            return None;
        }
        if unit_interval(seed, salt) > self.chance {
            return None;
        }
        let count = if self.count.min == self.count.max {
            self.count.min
        } else {
            let range = (self.count.max - self.count.min + 1) as u64;
            self.count.min + (lcg(seed, salt.wrapping_add(1)) % range) as u32
        };
        (count > 0).then_some((self.item, count))
    }

    fn snapshot(&self, block_id: &ContentId) -> BlockDropContentSnapshot {
        BlockDropContentSnapshot {
            block_id: block_id.clone(),
            item_byte: self.item.to_byte(),
            min_count: self.count.min,
            max_count: self.count.max,
            chance: self.chance,
            attributes: ordered_attributes(&self.attributes),
        }
    }
}

/// Errors returned by block-drop registry validation helpers.
#[cfg(feature = "items")]
#[derive(Debug, Clone, PartialEq)]
pub enum BlockDropRegistryError<I: ItemType> {
    /// A drop is attached to a block id that is not registered.
    UnknownBlockId { id: ContentId },
    /// A drop produces an item value that is not registered.
    UnknownItem { block_id: ContentId, item: I },
}

#[cfg(feature = "items")]
impl<I: ItemType + fmt::Debug> fmt::Display for BlockDropRegistryError<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownBlockId { id } => {
                write!(f, "drop table references unknown block id `{id}`")
            }
            Self::UnknownItem { block_id, item } => {
                write!(
                    f,
                    "drop table for block `{block_id}` references unknown item `{item:?}`"
                )
            }
        }
    }
}

#[cfg(feature = "items")]
impl<I: ItemType + fmt::Debug> std::error::Error for BlockDropRegistryError<I> {}

#[cfg(feature = "items")]
fn lcg(seed: u64, salt: u64) -> u64 {
    seed.wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407)
}

#[cfg(feature = "items")]
fn unit_interval(seed: u64, salt: u64) -> f32 {
    let value = lcg(seed, salt) >> 40;
    value as f32 / ((1u64 << 24) - 1) as f32
}

/// Registry that associates block content ids with author-defined item drops.
///
/// [`crate::items::DropsPlugin`] reads it when a voxel breaks; see
/// [`BlockDropRegistry::drops_for_voxel`].
#[cfg(feature = "items")]
#[derive(Debug, Clone, Resource)]
pub struct BlockDropRegistry<I: ItemType> {
    drops_by_block_id: HashMap<ContentId, Vec<BlockDropDefinition<I>>>,
}

#[cfg(feature = "items")]
impl<I: ItemType> Default for BlockDropRegistry<I> {
    fn default() -> Self {
        Self {
            drops_by_block_id: HashMap::new(),
        }
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> BlockDropRegistry<I> {
    /// Adds one drop definition for a block id.
    pub fn register_drop(&mut self, block_id: impl Into<ContentId>, drop: BlockDropDefinition<I>) {
        self.drops_by_block_id
            .entry(block_id.into())
            .or_default()
            .push(drop);
    }

    /// Returns all drops registered for a block id.
    pub fn get(&self, block_id: impl AsRef<str>) -> &[BlockDropDefinition<I>] {
        let id = ContentId::new(block_id.as_ref());
        self.drops_by_block_id
            .get(&id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Returns true when at least one drop exists for a block id.
    pub fn contains_block_id(&self, block_id: impl AsRef<str>) -> bool {
        let id = ContentId::new(block_id.as_ref());
        self.drops_by_block_id.contains_key(&id)
    }

    /// Returns the number of drops registered for one block id.
    pub fn len_for(&self, block_id: impl AsRef<str>) -> usize {
        self.get(block_id).len()
    }

    /// Iterates block ids and their drop lists in unspecified hash-map order.
    pub fn iter(&self) -> impl Iterator<Item = (&ContentId, &[BlockDropDefinition<I>])> {
        self.drops_by_block_id
            .iter()
            .map(|(id, drops)| (id, drops.as_slice()))
    }

    /// Returns deterministic serializable snapshots of all registered drops.
    pub fn snapshot(&self) -> Vec<BlockDropContentSnapshot> {
        let mut drops: Vec<_> = self
            .iter()
            .flat_map(|(block_id, drops)| drops.iter().map(|drop| drop.snapshot(block_id)))
            .collect();
        drops.sort_by(|left, right| {
            left.block_id
                .as_str()
                .cmp(right.block_id.as_str())
                .then(left.item_byte.cmp(&right.item_byte))
                .then(left.min_count.cmp(&right.min_count))
                .then(left.max_count.cmp(&right.max_count))
        });
        drops
    }

    /// Makes `drops` the only drops of `block_id`. An empty list leaves the
    /// block without drops.
    pub fn replace_drops(
        &mut self,
        block_id: impl Into<ContentId>,
        drops: impl IntoIterator<Item = BlockDropDefinition<I>>,
    ) {
        let block_id = block_id.into();
        let drops: Vec<_> = drops.into_iter().collect();
        if drops.is_empty() {
            self.drops_by_block_id.remove(&block_id);
        } else {
            self.drops_by_block_id.insert(block_id, drops);
        }
    }

    /// Rolls the drops of a broken `voxel`: its block is looked up in
    /// `blocks`, then each drop of that block, in registration order, rolls
    /// its chance and its count from `seed`. The same registry, voxel and
    /// seed always give the same drops.
    ///
    /// A voxel without a block definition, or a block without drops, drops
    /// nothing; there is no fallback from voxel bytes to item bytes.
    /// [`crate::items::DropsPlugin`] calls this with a seed from the broken
    /// voxel's world position.
    pub fn drops_for_voxel<V: VoxelType>(
        &self,
        voxel: V,
        blocks: &BlockRegistry<V>,
        seed: u64,
    ) -> Vec<(I, u32)> {
        self.get_for_voxel(voxel, blocks)
            .iter()
            .enumerate()
            .filter_map(|(index, drop)| drop.roll(seed, index as u64))
            .collect()
    }

    /// Returns all drops registered for a voxel value by first resolving it
    /// through a [`BlockRegistry`].
    pub fn get_for_voxel<V: VoxelType>(
        &self,
        voxel: V,
        blocks: &BlockRegistry<V>,
    ) -> &[BlockDropDefinition<I>] {
        let Some(block) = blocks.get_by_voxel(voxel) else {
            return &[];
        };
        self.get(block.id().as_str())
    }

    /// Validates that every drop references a registered block id.
    pub fn validate_blocks<V: VoxelType>(
        &self,
        blocks: &BlockRegistry<V>,
    ) -> Result<(), BlockDropRegistryError<I>> {
        for block_id in self.drops_by_block_id.keys() {
            if !blocks.contains_id(block_id.as_str()) {
                return Err(BlockDropRegistryError::UnknownBlockId {
                    id: block_id.clone(),
                });
            }
        }
        Ok(())
    }

    /// Validates that every drop produces a registered item value.
    pub fn validate_items(&self, items: &ItemRegistry<I>) -> Result<(), BlockDropRegistryError<I>> {
        for (block_id, drops) in &self.drops_by_block_id {
            for drop in drops {
                if items.get_by_item(drop.item()).is_none() {
                    return Err(BlockDropRegistryError::UnknownItem {
                        block_id: block_id.clone(),
                        item: drop.item(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Number of block ids with at least one registered drop.
    pub fn len(&self) -> usize {
        self.drops_by_block_id.len()
    }

    /// Returns true when no block drops are registered.
    pub fn is_empty(&self) -> bool {
        self.drops_by_block_id.is_empty()
    }
}

/// Horizontal plugin that initializes author-defined block-drop content.
#[cfg(feature = "items")]
pub struct BlockDropContentPlugin<I: ItemType = DefaultItem> {
    _marker: PhantomData<I>,
}

#[cfg(feature = "items")]
impl<I: ItemType> BlockDropContentPlugin<I> {
    /// Creates a new block-drop content plugin for item type `I`.
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> Default for BlockDropContentPlugin<I> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> Plugin for BlockDropContentPlugin<I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<BlockDropRegistry<I>>();
    }
}

/// Horizontal plugin that initializes author-defined content registries.
///
/// This plugin does not compose game presets or default content. It only
/// installs the resources that game authors populate.
pub struct VoxelContentPlugin<V: VoxelType = DefaultVoxel> {
    _marker: PhantomData<V>,
}

impl<V: VoxelType> VoxelContentPlugin<V> {
    /// Creates a new content plugin for voxel type `V`.
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl<V: VoxelType> Default for VoxelContentPlugin<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: VoxelType> Plugin for VoxelContentPlugin<V> {
    fn build(&self, app: &mut App) {
        app.init_resource::<BlockRegistry<V>>();
    }
}

fn ordered_attributes(
    attributes: &HashMap<String, ContentValue>,
) -> BTreeMap<String, ContentValue> {
    attributes
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn ordered_tags(tags: &HashSet<String>) -> Vec<String> {
    let mut tags: Vec<_> = tags.iter().cloned().collect();
    tags.sort();
    tags
}

// ─── Definitions of the built-in palettes ────────────────────────────────────

impl DefaultVoxel {
    /// Block definitions of the asteroid palette with its mining data.
    ///
    /// Nothing registers them for you; a game that uses [`DefaultVoxel`] and
    /// wants this hardness and these mining levels registers them at startup:
    ///
    /// ```rust
    /// use bevy::prelude::*;
    /// use voxel_framework::content::BlockRegistry;
    /// use voxel_framework::voxel::DefaultVoxel;
    ///
    /// fn register(mut blocks: ResMut<BlockRegistry<DefaultVoxel>>) {
    ///     for definition in DefaultVoxel::block_definitions() {
    ///         blocks.insert_or_replace(definition);
    ///     }
    /// }
    /// ```
    pub fn block_definitions() -> Vec<BlockDefinition<Self>> {
        [
            ("rock", Self::Rock, 3.0, 1),
            ("iron_ore", Self::IronOre, 4.0, 2),
            ("silicon_crystal", Self::SiliconCrystal, 2.5, 1),
            ("rare_mineral", Self::RareMineral, 5.0, 2),
        ]
        .into_iter()
        .map(|(id, voxel, hardness, level)| {
            BlockDefinition::new(id, voxel)
                .hardness(hardness)
                .mining_level(level)
        })
        .collect()
    }
}

impl crate::voxel::DefaultTerrainVoxel {
    /// Block definitions of the terrain palette with its mining data. Water
    /// is unbreakable (hardness `0.0`).
    ///
    /// Nothing registers them for you; see
    /// [`DefaultVoxel::block_definitions`] for how a game registers them.
    pub fn block_definitions() -> Vec<BlockDefinition<Self>> {
        [
            ("grass", Self::Grass, 0.5, 0),
            ("dirt", Self::Dirt, 0.5, 0),
            ("stone", Self::Stone, 3.0, 1),
            ("sand", Self::Sand, 0.5, 0),
            ("wood", Self::Wood, 1.5, 0),
            ("leaves", Self::Leaves, 0.3, 0),
            ("gravel", Self::Gravel, 0.75, 1),
            ("snow", Self::Snow, 0.3, 0),
            ("water", Self::Water, 0.0, 0),
            ("coal_ore", Self::CoalOre, 3.0, 1),
            ("iron_ore", Self::IronOre, 4.0, 2),
            ("cobblestone", Self::Cobblestone, 2.5, 1),
            ("sandstone", Self::Sandstone, 1.5, 1),
            ("planks", Self::Planks, 1.0, 0),
            ("brick", Self::Brick, 2.0, 1),
        ]
        .into_iter()
        .map(|(id, voxel, hardness, level)| {
            BlockDefinition::new(id, voxel)
                .hardness(hardness)
                .mining_level(level)
        })
        .collect()
    }
}

#[cfg(feature = "items")]
impl DefaultItem {
    /// Item definitions of the built-in items. The block items place the
    /// [`crate::voxel::DefaultTerrainVoxel`] of the same kind; the three
    /// pickaxes are tools.
    ///
    /// Nothing registers them for you; a game registers them at startup into
    /// [`ItemRegistry<DefaultItem>`], as with
    /// [`DefaultVoxel::block_definitions`].
    pub fn item_definitions() -> Vec<ItemDefinition<Self>> {
        use crate::voxel::DefaultTerrainVoxel as T;
        let blocks = [
            ("dirt", Self::Dirt, T::Dirt),
            ("sand", Self::Sand, T::Sand),
            ("wood", Self::Wood, T::Wood),
            ("gravel", Self::Gravel, T::Gravel),
            ("snow", Self::Snow, T::Snow),
            ("coal_ore", Self::CoalOre, T::CoalOre),
            ("iron_ore", Self::IronOre, T::IronOre),
            ("cobblestone", Self::Cobblestone, T::Cobblestone),
            ("sandstone", Self::Sandstone, T::Sandstone),
            ("planks", Self::Planks, T::Planks),
            ("brick", Self::Brick, T::Brick),
        ]
        .into_iter()
        .map(|(id, item, voxel)| ItemDefinition::new(id, item).places(voxel));
        let plain = [
            ("iron_ore_item", Self::IronOreItem),
            ("coal", Self::Coal),
            ("iron_ingot", Self::IronIngot),
            ("log", Self::Log),
            ("snowball", Self::Snowball),
            ("rock_fragment", Self::RockFragment),
            ("crystal", Self::Crystal),
            ("rare_mineral", Self::RareMineral),
        ]
        .into_iter()
        .map(|(id, item)| ItemDefinition::new(id, item));
        let tools = [
            ("wooden_pickaxe", Self::WoodenPickaxe, 1, 1.0),
            ("stone_pickaxe", Self::StonePickaxe, 1, 2.0),
            ("iron_pickaxe", Self::IronPickaxe, 2, 4.0),
        ]
        .into_iter()
        .map(|(id, item, level, speed)| ItemDefinition::new(id, item).tool(level, speed));
        blocks.chain(plain).chain(tools).collect()
    }

    /// Drops of the terrain blocks of
    /// [`crate::voxel::DefaultTerrainVoxel::block_definitions`]: each block
    /// with an item of the same kind drops one of it. Grass, stone, leaves
    /// and water drop nothing.
    ///
    /// Nothing registers them for you:
    ///
    /// ```rust
    /// use bevy::prelude::*;
    /// use voxel_framework::content::BlockDropRegistry;
    /// use voxel_framework::items::DefaultItem;
    ///
    /// fn register(mut drops: ResMut<BlockDropRegistry<DefaultItem>>) {
    ///     for (block_id, drop) in DefaultItem::terrain_block_drops() {
    ///         drops.register_drop(block_id, drop);
    ///     }
    /// }
    /// ```
    pub fn terrain_block_drops() -> Vec<(ContentId, BlockDropDefinition<Self>)> {
        [
            ("dirt", Self::Dirt),
            ("sand", Self::Sand),
            ("wood", Self::Wood),
            ("gravel", Self::Gravel),
            ("snow", Self::Snow),
            ("coal_ore", Self::CoalOre),
            ("iron_ore", Self::IronOre),
            ("cobblestone", Self::Cobblestone),
            ("sandstone", Self::Sandstone),
            ("planks", Self::Planks),
            ("brick", Self::Brick),
        ]
        .into_iter()
        .map(|(id, item)| (ContentId::from(id), BlockDropDefinition::fixed(item, 1)))
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::{App, MinimalPlugins};

    use super::*;
    #[cfg(feature = "items")]
    use crate::items::DefaultItem;
    use crate::voxel::DefaultTerrainVoxel;

    #[test]
    fn block_mining_data_has_defaults_and_is_looked_up_by_voxel() {
        let mut blocks = BlockRegistry::<DefaultTerrainVoxel>::default();
        blocks
            .register(
                BlockDefinition::new("stone", DefaultTerrainVoxel::Stone)
                    .hardness(3.0)
                    .mining_level(1),
            )
            .unwrap();
        blocks
            .register(BlockDefinition::new("dirt", DefaultTerrainVoxel::Dirt))
            .unwrap();

        assert_eq!(blocks.hardness_of(DefaultTerrainVoxel::Stone), 3.0);
        assert_eq!(blocks.mining_level_of(DefaultTerrainVoxel::Stone), 1);
        // A definition without mining data, and no definition at all.
        for voxel in [DefaultTerrainVoxel::Dirt, DefaultTerrainVoxel::Sand] {
            assert_eq!(blocks.hardness_of(voxel), DEFAULT_HARDNESS);
            assert_eq!(blocks.mining_level_of(voxel), DEFAULT_MINING_LEVEL);
        }
        let stone = blocks.get("stone").unwrap();
        assert_eq!(stone.hardness_value(), 3.0);
        assert_eq!(stone.mining_level_value(), 1);
        assert_eq!(stone.snapshot().hardness, 3.0);
        assert_eq!(stone.snapshot().mining_level, 1);
    }

    #[test]
    fn hardness_is_never_negative_or_not_finite() {
        let voxel = DefaultTerrainVoxel::Stone;
        assert_eq!(
            BlockDefinition::new("a", voxel)
                .hardness(-2.0)
                .hardness_value(),
            0.0
        );
        assert_eq!(
            BlockDefinition::new("b", voxel)
                .hardness(f32::NAN)
                .hardness_value(),
            DEFAULT_HARDNESS
        );
        assert_eq!(
            BlockDefinition::new("c", voxel)
                .hardness(f32::INFINITY)
                .hardness_value(),
            DEFAULT_HARDNESS
        );
    }

    #[test]
    fn built_in_block_definitions_keep_the_palette_numbers() {
        use crate::voxel::DefaultVoxel;
        let terrain = DefaultTerrainVoxel::block_definitions();
        let stone = terrain
            .iter()
            .find(|d| d.voxel() == DefaultTerrainVoxel::Stone)
            .unwrap();
        assert_eq!(
            (
                stone.id().as_str(),
                stone.hardness_value(),
                stone.mining_level_value()
            ),
            ("stone", 3.0, 1)
        );
        let water = terrain
            .iter()
            .find(|d| d.voxel() == DefaultTerrainVoxel::Water)
            .unwrap();
        assert_eq!(water.hardness_value(), 0.0, "water stays unbreakable");
        let coal = terrain
            .iter()
            .find(|d| d.voxel() == DefaultTerrainVoxel::CoalOre)
            .unwrap();
        assert_eq!(
            (
                coal.id().as_str(),
                coal.hardness_value(),
                coal.mining_level_value()
            ),
            ("coal_ore", 3.0, 1)
        );
        assert!(
            terrain
                .iter()
                .all(|d| d.voxel() != DefaultTerrainVoxel::Air)
        );
        assert_eq!(terrain.len(), 15);

        let asteroid = DefaultVoxel::block_definitions();
        let rare = asteroid
            .iter()
            .find(|d| d.voxel() == DefaultVoxel::RareMineral)
            .unwrap();
        assert_eq!((rare.hardness_value(), rare.mining_level_value()), (5.0, 2));
        assert_eq!(asteroid.len(), 4);

        // Every built-in definition registers without an id or voxel clash.
        let mut registry = BlockRegistry::<DefaultTerrainVoxel>::default();
        for definition in terrain {
            registry.register(definition).unwrap();
        }
    }

    #[cfg(feature = "items")]
    #[test]
    fn item_tool_data_has_defaults_and_is_looked_up_by_item() {
        let mut items = ItemRegistry::<DefaultItem>::default();
        items
            .register(ItemDefinition::new("iron_pickaxe", DefaultItem::IronPickaxe).tool(2, 4.0))
            .unwrap();
        items
            .register(ItemDefinition::new("dirt", DefaultItem::Dirt))
            .unwrap();
        assert_eq!(items.tool_of(DefaultItem::IronPickaxe), (2, 4.0));
        assert_eq!(items.tool_of(DefaultItem::Dirt), (0, 1.0));
        assert_eq!(items.tool_of(DefaultItem::StonePickaxe), (0, 1.0));
        let pickaxe = items.get("iron_pickaxe").unwrap();
        assert_eq!((pickaxe.tool_level(), pickaxe.tool_speed()), (2, 4.0));
        let snapshot = pickaxe.snapshot();
        assert_eq!((snapshot.tool_level, snapshot.tool_speed), (2, 4.0));
    }

    #[cfg(feature = "items")]
    #[test]
    fn built_in_item_definitions_keep_the_tool_numbers() {
        let items = DefaultItem::item_definitions();
        let tool = |item| {
            let d = items.iter().find(|d| d.item() == item).unwrap();
            (d.tool_level(), d.tool_speed())
        };
        assert_eq!(tool(DefaultItem::WoodenPickaxe), (1, 1.0));
        assert_eq!(tool(DefaultItem::StonePickaxe), (1, 2.0));
        assert_eq!(tool(DefaultItem::IronPickaxe), (2, 4.0));
        assert!(items.iter().all(|d| d.item() != DefaultItem::Empty));
        let mut registry = ItemRegistry::<DefaultItem>::default();
        for definition in items {
            registry.register(definition).unwrap();
        }
    }

    #[test]
    fn engine_properties_and_snapshot_come_from_the_voxel_type() {
        for voxel in [DefaultTerrainVoxel::Water, DefaultTerrainVoxel::Stone] {
            let definition = BlockDefinition::new("block", voxel)
                .named("Block")
                .tag("terrain")
                .attribute("fragile", true);
            let expected = BlockEngineProperties::from_voxel(voxel);
            assert_eq!(definition.engine(), expected);
            assert_eq!(definition.snapshot().engine, expected);
        }
    }

    #[test]
    fn block_definition_keeps_author_defined_attributes_and_tags() {
        let definition = BlockDefinition::new("regolith", DefaultTerrainVoxel::Sand)
            .named("Regolith")
            .tag("terrain")
            .attribute("hardness", 0.8)
            .attribute("dusty", true)
            .attribute("drops", ContentValue::strings(["regolith"]));

        assert_eq!(definition.id().as_str(), "regolith");
        assert_eq!(definition.voxel(), DefaultTerrainVoxel::Sand);
        assert_eq!(definition.display_name(), "Regolith");
        assert!(definition.has_tag("terrain"));
        assert_eq!(definition.number_attribute("hardness"), Some(0.8));
        assert_eq!(definition.bool_attribute("dusty"), Some(true));
        assert_eq!(
            definition.text_list_attribute("drops"),
            Some(&["regolith".to_owned()][..])
        );
    }

    #[test]
    fn content_value_number_accepts_integers_and_floats() {
        assert_eq!(ContentValue::from(5).as_number(), Some(5.0));
        assert_eq!(ContentValue::from(0.75).as_number(), Some(0.75));
        assert_eq!(ContentValue::from("not_a_number").as_number(), None);
    }

    #[test]
    fn registry_rejects_duplicate_ids_and_duplicate_voxels() {
        let mut registry = BlockRegistry::<DefaultTerrainVoxel>::default();
        registry
            .register(BlockDefinition::new("stone", DefaultTerrainVoxel::Stone))
            .expect("first block should register");

        let duplicate_id =
            registry.register(BlockDefinition::new("stone", DefaultTerrainVoxel::Dirt));
        assert!(matches!(
            duplicate_id,
            Err(ContentRegistryError::DuplicateId { .. })
        ));

        let duplicate_voxel = registry.register(BlockDefinition::new(
            "another_stone",
            DefaultTerrainVoxel::Stone,
        ));
        assert!(matches!(
            duplicate_voxel,
            Err(ContentRegistryError::DuplicateVoxel { .. })
        ));
    }

    #[test]
    fn registry_can_lookup_by_id_and_voxel() {
        let mut registry = BlockRegistry::<DefaultTerrainVoxel>::default();
        registry
            .register(BlockDefinition::new("wood", DefaultTerrainVoxel::Wood).tag("organic"))
            .expect("block should register");

        assert_eq!(registry.len(), 1);
        assert!(registry.contains_id("wood"));
        assert_eq!(
            registry.require("wood").expect("wood should exist").voxel(),
            DefaultTerrainVoxel::Wood
        );
        assert!(matches!(
            registry.require("missing"),
            Err(ContentRegistryError::MissingId { .. })
        ));
        assert!(
            registry
                .get_by_voxel(DefaultTerrainVoxel::Wood)
                .expect("wood voxel should resolve")
                .has_tag("organic")
        );
    }

    #[test]
    fn block_registry_snapshot_is_serializable_and_deterministic() {
        let mut registry = BlockRegistry::<DefaultTerrainVoxel>::default();
        registry
            .register(
                BlockDefinition::new("wood", DefaultTerrainVoxel::Wood)
                    .tag("organic")
                    .tag("solid")
                    .attribute("hardness", 1.5)
                    .attribute("flammable", true),
            )
            .expect("block should register");

        let snapshot = registry.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].id.as_str(), "wood");
        assert_eq!(snapshot[0].voxel_byte, DefaultTerrainVoxel::Wood.to_byte());
        assert_eq!(
            snapshot[0].tags,
            vec!["organic".to_owned(), "solid".to_owned()]
        );
        assert_eq!(
            snapshot[0]
                .attributes
                .get("hardness")
                .and_then(ContentValue::as_number),
            Some(1.5)
        );

        let json = serde_json::to_string(&snapshot).expect("snapshot should serialize");
        assert!(json.contains("\"id\":\"wood\""));
        assert!(json.contains("\"voxel_byte\""));
    }

    #[test]
    fn content_plugin_initializes_empty_registry_without_defaults() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(VoxelContentPlugin::<DefaultTerrainVoxel>::new());

        assert!(
            app.world()
                .resource::<BlockRegistry<DefaultTerrainVoxel>>()
                .is_empty(),
            "content plugin must not register game-specific default blocks"
        );
    }

    #[cfg(feature = "items")]
    #[test]
    fn item_definition_keeps_author_defined_attributes_and_tags() {
        let definition = ItemDefinition::new("dream_glass_shard", DefaultItem::Crystal)
            .named("Dream Glass Shard")
            .color_override([0.45, 0.75, 1.0, 1.0])
            .tag("ritual_material")
            .attribute("mana_conductivity", 12.0);

        assert_eq!(definition.id().as_str(), "dream_glass_shard");
        assert_eq!(definition.item(), DefaultItem::Crystal);
        assert_eq!(definition.display_name(), "Dream Glass Shard");
        assert_eq!(definition.color(), [0.45, 0.75, 1.0, 1.0]);
        assert!(definition.has_tag("ritual_material"));
        assert_eq!(definition.number_attribute("mana_conductivity"), Some(12.0));
    }

    #[cfg(feature = "items")]
    #[test]
    fn item_registry_rejects_duplicate_ids_and_duplicate_items() {
        let mut registry = ItemRegistry::<DefaultItem>::default();
        registry
            .register(ItemDefinition::new("sand_item", DefaultItem::Sand))
            .expect("first item should register");

        let duplicate_id =
            registry.register(ItemDefinition::new("sand_item", DefaultItem::Crystal));
        assert!(matches!(
            duplicate_id,
            Err(ItemRegistryError::DuplicateId { .. })
        ));

        let duplicate_item =
            registry.register(ItemDefinition::new("another_sand", DefaultItem::Sand));
        assert!(matches!(
            duplicate_item,
            Err(ItemRegistryError::DuplicateItem { .. })
        ));

        assert!(registry.require("sand_item").is_ok());
        assert!(matches!(
            registry.require("missing"),
            Err(ItemRegistryError::MissingId { .. })
        ));
    }

    #[cfg(feature = "items")]
    #[test]
    fn item_registry_snapshot_is_serializable_and_deterministic() {
        let mut registry = ItemRegistry::<DefaultItem>::default();
        registry
            .register(
                ItemDefinition::new("dream_glass_shard", DefaultItem::Crystal)
                    .tag("ritual_material")
                    .attribute("mana_conductivity", 12.0),
            )
            .expect("item should register");

        let snapshot = registry.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].id.as_str(), "dream_glass_shard");
        assert_eq!(snapshot[0].item_byte, DefaultItem::Crystal.to_byte());
        assert_eq!(snapshot[0].tags, vec!["ritual_material".to_owned()]);

        let json = serde_json::to_string(&snapshot).expect("snapshot should serialize");
        assert!(json.contains("\"item_byte\""));
    }

    #[cfg(feature = "items")]
    #[test]
    fn block_drop_registry_resolves_drops_by_block_id_and_voxel() {
        let mut blocks = BlockRegistry::<DefaultTerrainVoxel>::default();
        blocks
            .register(BlockDefinition::new(
                "moon_regolith",
                DefaultTerrainVoxel::Sand,
            ))
            .expect("block should register");

        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::new(DefaultItem::Sand, DropCount::range(3, 1)).with_chance(1.4),
        );

        let by_id = drops.get("moon_regolith");
        assert_eq!(by_id.len(), 1);
        assert_eq!(by_id[0].item(), DefaultItem::Sand);
        assert_eq!(by_id[0].count(), DropCount { min: 1, max: 3 });
        assert_eq!(by_id[0].chance(), 1.0);
        assert!(drops.contains_block_id("moon_regolith"));
        assert_eq!(drops.len_for("moon_regolith"), 1);

        let by_voxel = drops.get_for_voxel(DefaultTerrainVoxel::Sand, &blocks);
        assert_eq!(by_voxel.len(), 1);
        assert_eq!(by_voxel[0].item(), DefaultItem::Sand);
        assert!(
            drops
                .get_for_voxel(DefaultTerrainVoxel::Stone, &blocks)
                .is_empty()
        );
    }

    #[cfg(feature = "items")]
    #[test]
    fn block_drop_registry_validates_block_and_item_references() {
        let mut blocks = BlockRegistry::<DefaultTerrainVoxel>::default();
        blocks
            .register(BlockDefinition::new(
                "moon_regolith",
                DefaultTerrainVoxel::Sand,
            ))
            .expect("block should register");

        let mut items = ItemRegistry::<DefaultItem>::default();
        items
            .register(ItemDefinition::new("moon_regolith", DefaultItem::Sand))
            .expect("item should register");

        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::fixed(DefaultItem::Sand, 1),
        );

        assert!(drops.validate_blocks(&blocks).is_ok());
        assert!(drops.validate_items(&items).is_ok());

        drops.register_drop(
            "missing_block",
            BlockDropDefinition::fixed(DefaultItem::Sand, 1),
        );
        assert!(matches!(
            drops.validate_blocks(&blocks),
            Err(BlockDropRegistryError::UnknownBlockId { .. })
        ));

        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::fixed(DefaultItem::Crystal, 1),
        );
        assert!(matches!(
            drops.validate_items(&items),
            Err(BlockDropRegistryError::UnknownItem { .. })
        ));
    }

    #[cfg(feature = "items")]
    #[test]
    fn an_item_places_the_voxel_its_definition_names() {
        let mut items = ItemRegistry::<DefaultItem>::default();
        items
            .register(
                ItemDefinition::new("dirt", DefaultItem::Dirt).places(DefaultTerrainVoxel::Dirt),
            )
            .unwrap();
        items
            .register(ItemDefinition::new("coal", DefaultItem::Coal))
            .unwrap();
        items
            .register(
                ItemDefinition::new("air", DefaultItem::Sand).places(DefaultTerrainVoxel::Air),
            )
            .unwrap();

        assert_eq!(
            items.voxel_for::<DefaultTerrainVoxel>(DefaultItem::Dirt),
            Some(DefaultTerrainVoxel::Dirt)
        );
        assert_eq!(
            items.voxel_for::<DefaultTerrainVoxel>(DefaultItem::Coal),
            None
        );
        assert_eq!(
            items.voxel_for::<DefaultTerrainVoxel>(DefaultItem::Sand),
            None
        );
        assert_eq!(
            items.voxel_for::<DefaultTerrainVoxel>(DefaultItem::Brick),
            None
        );
        let dirt = items
            .snapshot()
            .into_iter()
            .find(|s| s.id.as_str() == "dirt")
            .unwrap();
        assert_eq!(
            dirt.places_voxel_byte,
            Some(DefaultTerrainVoxel::Dirt.to_byte())
        );
    }

    #[cfg(feature = "items")]
    #[test]
    fn built_in_block_items_place_their_terrain_voxel() {
        let mut items = ItemRegistry::<DefaultItem>::default();
        for definition in DefaultItem::item_definitions() {
            items.insert_or_replace(definition);
        }
        for (item, voxel) in [
            (DefaultItem::Dirt, DefaultTerrainVoxel::Dirt),
            (DefaultItem::Sand, DefaultTerrainVoxel::Sand),
            (DefaultItem::Wood, DefaultTerrainVoxel::Wood),
            (DefaultItem::Gravel, DefaultTerrainVoxel::Gravel),
            (DefaultItem::Snow, DefaultTerrainVoxel::Snow),
            (DefaultItem::CoalOre, DefaultTerrainVoxel::CoalOre),
            (DefaultItem::IronOre, DefaultTerrainVoxel::IronOre),
            (DefaultItem::Cobblestone, DefaultTerrainVoxel::Cobblestone),
            (DefaultItem::Sandstone, DefaultTerrainVoxel::Sandstone),
            (DefaultItem::Planks, DefaultTerrainVoxel::Planks),
            (DefaultItem::Brick, DefaultTerrainVoxel::Brick),
        ] {
            assert_eq!(
                items.voxel_for::<DefaultTerrainVoxel>(item),
                Some(voxel),
                "{item:?}"
            );
        }
        for item in [
            DefaultItem::Coal,
            DefaultItem::Log,
            DefaultItem::IronPickaxe,
        ] {
            assert_eq!(
                items.voxel_for::<DefaultTerrainVoxel>(item),
                None,
                "{item:?}"
            );
        }
    }

    #[cfg(feature = "items")]
    fn moon_regolith() -> BlockRegistry<DefaultTerrainVoxel> {
        let mut blocks = BlockRegistry::<DefaultTerrainVoxel>::default();
        blocks
            .register(BlockDefinition::new(
                "moon_regolith",
                DefaultTerrainVoxel::Sand,
            ))
            .expect("block should register");
        blocks
    }

    #[cfg(feature = "items")]
    #[test]
    fn drops_for_voxel_rolls_the_drops_of_its_block_in_order() {
        let blocks = moon_regolith();
        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::new(DefaultItem::Sand, DropCount::range(1, 3)),
        );
        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::fixed(DefaultItem::Crystal, 1).with_chance(1.0),
        );

        for seed in [0, 42, 12345] {
            let rolled = drops.drops_for_voxel(DefaultTerrainVoxel::Sand, &blocks, seed);
            assert_eq!(rolled.len(), 2);
            assert_eq!(rolled[0].0, DefaultItem::Sand);
            assert!((1..=3).contains(&rolled[0].1));
            assert_eq!(rolled[1], (DefaultItem::Crystal, 1));
            assert_eq!(
                rolled,
                drops.drops_for_voxel(DefaultTerrainVoxel::Sand, &blocks, seed),
                "the same seed rolls the same drops"
            );
        }
    }

    #[cfg(feature = "items")]
    #[test]
    fn a_voxel_without_a_block_or_without_drops_drops_nothing() {
        let blocks = moon_regolith();
        let drops = BlockDropRegistry::<DefaultItem>::default();
        // Dirt has no block definition; its byte is also an item byte.
        assert!(
            drops
                .drops_for_voxel(DefaultTerrainVoxel::Dirt, &blocks, 0)
                .is_empty()
        );
        // Sand is a block, without drops.
        assert!(
            drops
                .drops_for_voxel(DefaultTerrainVoxel::Sand, &blocks, 0)
                .is_empty()
        );
    }

    #[cfg(feature = "items")]
    #[test]
    fn a_drop_of_chance_zero_never_drops() {
        let blocks = moon_regolith();
        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::fixed(DefaultItem::Cobblestone, 1),
        );
        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::fixed(DefaultItem::Coal, 1).with_chance(0.0),
        );
        for seed in 0..64 {
            assert_eq!(
                drops.drops_for_voxel(DefaultTerrainVoxel::Sand, &blocks, seed),
                vec![(DefaultItem::Cobblestone, 1)]
            );
        }
    }

    #[cfg(feature = "items")]
    #[test]
    fn replace_drops_makes_them_the_only_drops_of_the_block() {
        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        for (block_id, drop) in DefaultItem::terrain_block_drops() {
            drops.register_drop(block_id, drop);
        }
        drops.replace_drops("wood", [BlockDropDefinition::fixed(DefaultItem::Log, 1)]);
        let mut blocks = BlockRegistry::<DefaultTerrainVoxel>::default();
        for definition in DefaultTerrainVoxel::block_definitions() {
            blocks.insert_or_replace(definition);
        }
        assert_eq!(
            drops.drops_for_voxel(DefaultTerrainVoxel::Wood, &blocks, 0),
            vec![(DefaultItem::Log, 1)]
        );

        drops.replace_drops("wood", []);
        assert!(
            drops
                .drops_for_voxel(DefaultTerrainVoxel::Wood, &blocks, 0)
                .is_empty()
        );
        assert!(!drops.contains_block_id("wood"));
    }

    #[cfg(feature = "items")]
    #[test]
    fn built_in_terrain_drops_are_the_old_byte_identity() {
        let mut blocks = BlockRegistry::<DefaultTerrainVoxel>::default();
        for definition in DefaultTerrainVoxel::block_definitions() {
            blocks.insert_or_replace(definition);
        }
        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        for (block_id, drop) in DefaultItem::terrain_block_drops() {
            drops.register_drop(block_id, drop);
        }
        drops
            .validate_blocks(&blocks)
            .expect("every built-in drop names a built-in block");

        for byte in 1..=255u8 {
            let voxel = DefaultTerrainVoxel::from_byte(byte);
            if voxel == DefaultTerrainVoxel::Air {
                continue;
            }
            let identity = DefaultItem::from_byte(byte);
            let expected = if identity.is_empty() {
                Vec::new()
            } else {
                vec![(identity, 1)]
            };
            assert_eq!(
                drops.drops_for_voxel(voxel, &blocks, 7),
                expected,
                "{voxel:?}"
            );
        }
    }

    #[cfg(feature = "items")]
    #[test]
    fn block_drop_registry_snapshot_is_serializable_and_deterministic() {
        let mut drops = BlockDropRegistry::<DefaultItem>::default();
        drops.register_drop(
            "moon_regolith",
            BlockDropDefinition::new(DefaultItem::Sand, DropCount::range(3, 1))
                .with_chance(0.5)
                .attribute("source", "surface_layer"),
        );

        let snapshot = drops.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].block_id.as_str(), "moon_regolith");
        assert_eq!(snapshot[0].item_byte, DefaultItem::Sand.to_byte());
        assert_eq!(snapshot[0].min_count, 1);
        assert_eq!(snapshot[0].max_count, 3);
        assert_eq!(snapshot[0].chance, 0.5);

        let json = serde_json::to_string(&snapshot).expect("snapshot should serialize");
        assert!(json.contains("\"block_id\":\"moon_regolith\""));
        assert!(json.contains("\"chance\":0.5"));
    }

    #[cfg(feature = "items")]
    #[test]
    fn item_and_drop_plugins_initialize_empty_registries_without_defaults() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(ItemContentPlugin::<DefaultItem>::new());
        app.add_plugins(BlockDropContentPlugin::<DefaultItem>::new());

        assert!(
            app.world()
                .resource::<ItemRegistry<DefaultItem>>()
                .is_empty(),
            "item content plugin must not register game-specific default items"
        );
        assert!(
            app.world()
                .resource::<BlockDropRegistry<DefaultItem>>()
                .is_empty(),
            "block-drop content plugin must not register game-specific default drops"
        );
    }
}
