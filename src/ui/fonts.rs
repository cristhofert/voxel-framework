//! Shared font selection for the built-in UI plugins.

use bevy::ecs::message::MessageCursor;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// Fonts used by the text that the built-in UI plugins draw.
///
/// [`LoadingScreenPlugin`](crate::ui::LoadingScreenPlugin),
/// [`VoxelHudPlugin`](crate::ui::VoxelHudPlugin), `HotbarContentPlugin` and
/// `PickupNotificationPlugin` (the last two with the `items` feature) each
/// initialize this resource with [`Default`] when the game has not inserted
/// one, and never replace one that is already there. The default holds two
/// default handles, which select the engine default font: with no font
/// configured every text is drawn exactly as before this resource existed.
///
/// | Field     | Used by                                                        |
/// |-----------|----------------------------------------------------------------|
/// | `display` | Loading screen title, titles of the pause menu and the settings screen |
/// | `text`    | Retained HUD text, hotbar item name, symbols and counts, pickup notification lines, text of the pause menu and the settings screen |
///
/// One retained HUD element can use another font through
/// [`HudElementDefinition::font`](crate::ui::HudElementDefinition::font),
/// which takes precedence over `text`.
///
/// The pause menu and the settings screen follow this resource with two
/// differences, because they fall back to the embedded NotoSans font instead
/// of the engine default. A field left at its default handle is not used:
/// without a `display` font the titles use the font of the menu text, and
/// without a `text` font the menu keeps
/// [`PauseMenuConfig::font`](crate::ui::PauseMenuConfig::font). And a
/// `PauseMenuConfig::font` the game set itself stays the font of the menu
/// text, whatever `text` is; the titles still use `display`. The menus read
/// the resource when they open, and [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin)
/// does not initialize it. The debug overlay always uses the engine default
/// font.
///
/// # Changing fonts at runtime
///
/// A change to this resource is applied to the text that is already on
/// screen, not only to text spawned later: the loading screen title, the
/// hotbar text and the visible pickup notifications are updated in
/// `PostUpdate` of the frame in which the resource changed, and the retained
/// HUD in its next [`HudSystemSet::Render`](crate::ui::HudSystemSet::Render)
/// pass. A game can therefore insert the resource from a `Startup` system or
/// after its fonts finished loading, without ordering that system against the
/// plugins.
///
/// The framework only stores the handles. Loading the font assets, and keeping
/// them alive, is up to the game.
///
/// # Font weight
///
/// Any file can be used, whatever its weight: once a font is loaded, the
/// framework sets [`TextFont::weight`] of its own text to the weight class of
/// the file, so a bold-only or light family is drawn in its own face. Bevy
/// asks the text engine for the weight of `TextFont`, 400 unless it is set, and
/// a face is only taken at exactly that weight. Text of the game is not
/// changed: give it the weight of its file, for example
/// [`FontWeight::BOLD`] for a bold file.
///
/// The struct is `#[non_exhaustive]`: build it with [`UiFonts::new`] or
/// [`UiFonts::uniform`], or change the fields of [`UiFonts::default`].
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// fn load_fonts(mut commands: Commands, asset_server: Res<AssetServer>) {
///     commands.insert_resource(UiFonts::new(
///         asset_server.load("fonts/Display.ttf"),
///         asset_server.load("fonts/Text.ttf"),
///     ));
/// }
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(UiPlugin)
///     .add_systems(Startup, load_fonts)
///     .run();
/// ```
#[derive(Resource, Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct UiFonts {
    /// Font of titles and other large, short text.
    pub display: Handle<Font>,
    /// Font of labels, numbers and other running text.
    pub text: Handle<Font>,
}

impl UiFonts {
    /// Creates the resource with a font for titles and a font for running text.
    pub fn new(display: Handle<Font>, text: Handle<Font>) -> Self {
        Self { display, text }
    }

    /// Creates the resource with the same font for titles and running text.
    pub fn uniform(font: Handle<Font>) -> Self {
        Self {
            display: font.clone(),
            text: font,
        }
    }
}

/// Which [`UiFonts`] field a framework-owned text entity follows.
///
/// Text carrying this component gets its font replaced whenever [`UiFonts`]
/// changes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiFontRole {
    /// Follows [`UiFonts::display`].
    Display,
    /// Follows [`UiFonts::text`].
    #[cfg_attr(not(any(test, feature = "items")), allow(dead_code))]
    Text,
}

impl UiFontRole {
    /// Font of this role, or the engine default when the game runs the
    /// spawning system without a plugin that initializes [`UiFonts`].
    pub(crate) fn font(self, fonts: Option<&UiFonts>) -> Handle<Font> {
        match (self, fonts) {
            (_, None) => Handle::default(),
            (Self::Display, Some(fonts)) => fonts.display.clone(),
            (Self::Text, Some(fonts)) => fonts.text.clone(),
        }
    }
}

/// Applies a changed [`UiFonts`] to the text that is already spawned.
fn apply_ui_fonts(fonts: Res<UiFonts>, mut texts: Query<(&UiFontRole, &mut TextFont)>) {
    if !fonts.is_changed() {
        return;
    }
    for (role, mut text_font) in &mut texts {
        let font = role.font(Some(&fonts));
        if text_font.font != font {
            text_font.font = font;
        }
    }
}

/// Internal plugin shared by the UI plugins that tag text with [`UiFontRole`].
struct UiFontsPlugin;

impl Plugin for UiFontsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiFonts>().add_systems(
            PostUpdate,
            apply_ui_fonts
                .before(bevy::ui::UiSystems::Prepare)
                .before(FontWeightSystems),
        );
    }
}

/// Initializes [`UiFonts`] and its runtime update once per app, whichever UI
/// plugins are added.
pub(crate) fn register_ui_fonts(app: &mut App) {
    if !app.is_plugin_added::<UiFontsPlugin>() {
        app.add_plugins(UiFontsPlugin);
    }
    register_font_file_weight(app);
}

/// Marks framework text whose [`TextFont::weight`] follows its font file.
///
/// Bevy 0.18 lays text out with the family of the font file but with the
/// weight of `TextFont`, which is [`FontWeight::NORMAL`] unless the spawner
/// sets it. cosmic-text only takes a face of that family at exactly that
/// weight, so a bold or light file was skipped and the text was drawn in a
/// fallback face, such as another font already on screen (issue #115). The
/// framework never asks for a weight: it means the file, so its text asks
/// for the weight the file has.
#[derive(Component, Debug, Clone, Copy, Default)]
pub(crate) struct FontWeightFromFile;

/// Weight class of the face Bevy draws from `font`, or `None` when the data
/// is not a font.
///
/// Follows what `fontdb` does when Bevy loads the file: Bevy uses the last
/// face of a collection, and a face without an `OS/2` table is normal.
pub(crate) fn font_file_weight(font: &Font) -> Option<FontWeight> {
    let data = font.data.as_slice();
    let index = ttf_parser::fonts_in_collection(data).map_or(0, |count| count.saturating_sub(1));
    let face = ttf_parser::RawFace::parse(data, index).ok()?;
    let weight = face
        .table(ttf_parser::Tag::from_bytes(b"OS/2"))
        .and_then(ttf_parser::os2::Table::parse)
        .map_or(ttf_parser::Weight::Normal, |table| table.weight());
    Some(FontWeight(weight.to_number()))
}

/// Sets the weight of marked text to the weight of its font file.
///
/// Fonts that are not loaded yet are tried again each frame. A reloaded or
/// removed font is read again. Text whose weight is already right is not
/// touched, so change detection stays quiet.
fn apply_font_file_weight(
    fonts: Option<Res<Assets<Font>>>,
    events: Option<Res<Messages<AssetEvent<Font>>>>,
    mut cursor: Local<MessageCursor<AssetEvent<Font>>>,
    mut weights: Local<HashMap<AssetId<Font>, Option<FontWeight>>>,
    mut texts: Query<&mut TextFont, With<FontWeightFromFile>>,
) {
    let Some(fonts) = fonts else {
        return;
    };
    if let Some(events) = events {
        for event in cursor.read(&events) {
            if let AssetEvent::Modified { id } | AssetEvent::Removed { id } = event {
                weights.remove(id);
            }
        }
    }
    for mut text_font in &mut texts {
        let id = text_font.font.id();
        let weight = match weights.get(&id) {
            Some(weight) => *weight,
            None => {
                let Some(font) = fonts.get(id) else {
                    continue;
                };
                *weights.entry(id).or_insert(font_file_weight(font))
            }
        };
        if let Some(weight) = weight
            && text_font.weight != weight
        {
            text_font.weight = weight;
        }
    }
}

/// Runs [`apply_font_file_weight`], after [`apply_ui_fonts`] and before the
/// UI text of the frame is laid out.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct FontWeightSystems;

/// Internal plugin shared by the UI plugins that mark text with
/// [`FontWeightFromFile`].
struct FontWeightPlugin;

impl Plugin for FontWeightPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            PostUpdate,
            FontWeightSystems.before(bevy::ui::UiSystems::Prepare),
        )
        .add_systems(PostUpdate, apply_font_file_weight.in_set(FontWeightSystems));
    }
}

/// Wires [`apply_font_file_weight`] once per app, whichever UI plugins are
/// added.
pub(crate) fn register_font_file_weight(app: &mut App) {
    if !app.is_plugin_added::<FontWeightPlugin>() {
        app.add_plugins(FontWeightPlugin);
    }
}

/// Distinct placeholder handles for headless tests; no font asset is loaded.
#[cfg(test)]
pub(crate) mod test_fonts {
    use bevy::asset::uuid_handle;
    use bevy::prelude::*;

    pub(crate) fn display() -> Handle<Font> {
        uuid_handle!("6f1c2f0e-5a0b-4f0e-9d53-0d5d3c3f7a01")
    }

    pub(crate) fn text() -> Handle<Font> {
        uuid_handle!("6f1c2f0e-5a0b-4f0e-9d53-0d5d3c3f7a02")
    }

    pub(crate) fn other() -> Handle<Font> {
        uuid_handle!("6f1c2f0e-5a0b-4f0e-9d53-0d5d3c3f7a03")
    }
}

/// Font files and an app for the tests of [`apply_font_file_weight`].
#[cfg(test)]
mod weight_tests {
    use super::*;
    use bevy::text::{
        ComputedTextBlock, CosmicFontSystem, FontHinting, Justify, LineBreak, LineHeight,
        TextBounds, TextPipeline,
    };

    const NOTO_SANS: &[u8] = include_bytes!("NotoSans-Regular.ttf");

    /// Offset of the `OS/2` table in a single-face font file.
    fn os2_offset(data: &[u8]) -> usize {
        let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        (0..tables)
            .map(|i| 12 + i * 16)
            .find(|&record| &data[record..record + 4] == b"OS/2")
            .map(|record| u32::from_be_bytes(data[record + 8..record + 12].try_into().unwrap()))
            .expect("the test font has an OS/2 table") as usize
    }

    /// The embedded NotoSans with another weight class, and with the family
    /// renamed to `Noto Sanz` when `rename` is true, so that it is not a
    /// family of the fallback lists of cosmic-text.
    fn noto(weight: u16, rename: bool) -> Font {
        let mut data = NOTO_SANS.to_vec();
        let offset = os2_offset(&data) + 4;
        data[offset..offset + 2].copy_from_slice(&weight.to_be_bytes());
        if rename {
            let ascii = b"Noto Sans".to_vec();
            let utf16: Vec<u8> = "Noto Sans"
                .encode_utf16()
                .flat_map(u16::to_be_bytes)
                .collect();
            for (from, to) in [
                (ascii.clone(), b"Noto Sanz".to_vec()),
                (
                    utf16,
                    "Noto Sanz"
                        .encode_utf16()
                        .flat_map(u16::to_be_bytes)
                        .collect(),
                ),
            ] {
                let mut i = 0;
                while i + from.len() <= data.len() {
                    if data[i..i + from.len()] == from[..] {
                        data[i..i + from.len()].copy_from_slice(&to);
                        i += from.len();
                    } else {
                        i += 1;
                    }
                }
            }
        }
        Font::try_from_bytes(data).unwrap()
    }

    #[derive(Component)]
    struct GameText;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Font>();
        register_font_file_weight(&mut app);
        app
    }

    fn add_font(app: &mut App, font: Font) -> Handle<Font> {
        app.world_mut().resource_mut::<Assets<Font>>().add(font)
    }

    fn weight(app: &App, entity: Entity) -> FontWeight {
        app.world().get::<TextFont>(entity).unwrap().weight
    }

    #[test]
    fn the_weight_is_read_from_the_file() {
        assert_eq!(font_file_weight(&noto(400, false)), Some(FontWeight(400)));
        assert_eq!(font_file_weight(&noto(700, false)), Some(FontWeight(700)));
        assert_eq!(font_file_weight(&noto(300, true)), Some(FontWeight(300)));
        let not_a_font = Font {
            data: std::sync::Arc::new(vec![0; 16]),
        };
        assert_eq!(font_file_weight(&not_a_font), None);
    }

    #[test]
    fn framework_text_takes_the_weight_of_its_file_and_game_text_keeps_its_own() {
        let mut app = app();
        let bold = add_font(&mut app, noto(700, false));
        let framework = app
            .world_mut()
            .spawn((
                FontWeightFromFile,
                TextFont::default().with_font(bold.clone()),
            ))
            .id();
        let game = app
            .world_mut()
            .spawn((GameText, TextFont::default().with_font(bold)))
            .id();
        app.update();
        assert_eq!(weight(&app, framework), FontWeight::BOLD);
        assert_eq!(weight(&app, game), FontWeight::NORMAL);
    }

    #[test]
    fn the_weight_follows_a_font_that_loads_later() {
        let mut app = app();
        let handle = app.world().resource::<Assets<Font>>().reserve_handle();
        let text = app
            .world_mut()
            .spawn((
                FontWeightFromFile,
                TextFont::default().with_font(handle.clone()),
            ))
            .id();
        app.update();
        assert_eq!(weight(&app, text), FontWeight::NORMAL);

        app.world_mut()
            .resource_mut::<Assets<Font>>()
            .insert(handle.id(), noto(700, false))
            .unwrap();
        app.update();
        assert_eq!(weight(&app, text), FontWeight::BOLD);
    }

    #[test]
    fn the_weight_follows_a_changed_font_and_a_reloaded_file() {
        let mut app = app();
        let bold = add_font(&mut app, noto(700, false));
        let regular = add_font(&mut app, noto(400, false));
        let text = app
            .world_mut()
            .spawn((
                FontWeightFromFile,
                TextFont::default().with_font(bold.clone()),
            ))
            .id();
        app.update();
        assert_eq!(weight(&app, text), FontWeight::BOLD);

        app.world_mut().get_mut::<TextFont>(text).unwrap().font = regular;
        app.update();
        assert_eq!(weight(&app, text), FontWeight::NORMAL);

        app.world_mut().get_mut::<TextFont>(text).unwrap().font = bold.clone();
        app.update();
        assert_eq!(weight(&app, text), FontWeight::BOLD);

        app.world_mut()
            .resource_mut::<Assets<Font>>()
            .insert(bold.id(), noto(300, false))
            .unwrap();
        // The event of the reload is read one frame after the asset changed.
        app.update();
        app.update();
        assert_eq!(weight(&app, text), FontWeight::LIGHT);
    }

    #[test]
    fn a_font_swapped_through_ui_fonts_gets_its_weight_in_the_same_frame() {
        let mut app = app();
        register_ui_fonts(&mut app);
        let bold = add_font(&mut app, noto(700, false));
        let text = app
            .world_mut()
            .spawn((UiFontRole::Text, FontWeightFromFile, TextFont::default()))
            .id();
        app.update();
        app.insert_resource(UiFonts::uniform(bold.clone()));
        app.update();
        let font = app.world().get::<TextFont>(text).unwrap();
        assert_eq!(font.font, bold);
        assert_eq!(font.weight, FontWeight::BOLD);
    }

    /// Families of the faces Bevy's text pipeline uses to lay out `text`
    /// with `font`, after a first text with `other` loaded that file.
    fn faces_used(fonts: &Assets<Font>, other: &TextFont, font: &TextFont) -> Vec<String> {
        let mut pipeline = TextPipeline::default();
        let mut font_system = CosmicFontSystem::default();
        let mut layout = |text_font: &TextFont, computed: &mut ComputedTextBlock| {
            pipeline
                .update_buffer(
                    fonts,
                    std::iter::once((
                        Entity::PLACEHOLDER,
                        0,
                        "Paused",
                        text_font,
                        Color::WHITE,
                        LineHeight::default(),
                    )),
                    LineBreak::WordBoundary,
                    Justify::Left,
                    TextBounds::UNBOUNDED,
                    1.0,
                    computed,
                    &mut font_system,
                    FontHinting::default(),
                )
                .unwrap();
        };
        layout(other, &mut ComputedTextBlock::default());
        let mut computed = ComputedTextBlock::default();
        layout(font, &mut computed);
        let mut families: Vec<String> = computed
            .buffer()
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| {
                font_system.0.db().face(glyph.font_id).unwrap().families[0]
                    .0
                    .clone()
            })
            .collect();
        families.dedup();
        families
    }

    /// The case of issue #115: a bold file and a regular file of a family
    /// that cosmic-text names in its Linux fallback list.
    #[test]
    fn the_text_pipeline_draws_a_bold_file_in_its_own_face_with_its_weight() {
        let mut fonts = Assets::<Font>::default();
        let bold = fonts.add(noto(700, true));
        let fallback = TextFont::default().with_font(fonts.add(noto(400, false)));
        // What Bevy does with the weight left at its default: another
        // loaded font draws the text.
        #[cfg(target_os = "linux")]
        assert_eq!(
            faces_used(
                &fonts,
                &fallback,
                &TextFont::default().with_font(bold.clone())
            ),
            ["Noto Sans"]
        );

        let fixed = TextFont {
            weight: font_file_weight(fonts.get(&bold).unwrap()).unwrap(),
            ..TextFont::default().with_font(bold)
        };
        assert_eq!(faces_used(&fonts, &fallback, &fixed), ["Noto Sanz"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component)]
    struct Untagged;

    #[test]
    fn default_fonts_are_the_engine_default_handles() {
        let fonts = UiFonts::default();
        assert_eq!(fonts.display, Handle::<Font>::default());
        assert_eq!(fonts.text, Handle::<Font>::default());
        assert_ne!(test_fonts::display(), Handle::<Font>::default());
        assert_ne!(test_fonts::display(), test_fonts::text());
    }

    #[test]
    fn uniform_uses_one_font_for_both_roles() {
        let fonts = UiFonts::uniform(test_fonts::other());
        assert_eq!(fonts.display, test_fonts::other());
        assert_eq!(fonts.text, test_fonts::other());
    }

    #[test]
    fn role_without_the_resource_is_the_engine_default_font() {
        assert_eq!(UiFontRole::Display.font(None), Handle::<Font>::default());
        assert_eq!(UiFontRole::Text.font(None), Handle::<Font>::default());
    }

    #[test]
    fn registering_twice_keeps_the_fonts_inserted_by_the_game() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(UiFonts::new(test_fonts::display(), test_fonts::text()));
        register_ui_fonts(&mut app);
        register_ui_fonts(&mut app);
        app.update();
        assert_eq!(
            *app.world().resource::<UiFonts>(),
            UiFonts::new(test_fonts::display(), test_fonts::text())
        );
    }

    #[test]
    fn changed_fonts_reach_tagged_text_and_leave_other_text_alone() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        register_ui_fonts(&mut app);
        let title = app
            .world_mut()
            .spawn((UiFontRole::Display, TextFont::from_font_size(32.0)))
            .id();
        let label = app
            .world_mut()
            .spawn((UiFontRole::Text, TextFont::from_font_size(14.0)))
            .id();
        let game_text = app
            .world_mut()
            .spawn((Untagged, TextFont::from_font_size(20.0)))
            .id();
        app.update();
        let font = |app: &App, entity: Entity| app.world().get::<TextFont>(entity).unwrap().clone();
        assert_eq!(font(&app, title), TextFont::from_font_size(32.0));
        assert_eq!(font(&app, label), TextFont::from_font_size(14.0));

        app.insert_resource(UiFonts::new(test_fonts::display(), test_fonts::text()));
        app.update();
        assert_eq!(
            font(&app, title),
            TextFont::from_font_size(32.0).with_font(test_fonts::display())
        );
        assert_eq!(
            font(&app, label),
            TextFont::from_font_size(14.0).with_font(test_fonts::text())
        );
        assert_eq!(font(&app, game_text), TextFont::from_font_size(20.0));

        app.world_mut().resource_mut::<UiFonts>().text = test_fonts::other();
        app.update();
        assert_eq!(font(&app, title).font, test_fonts::display());
        assert_eq!(font(&app, label).font, test_fonts::other());
    }
}
