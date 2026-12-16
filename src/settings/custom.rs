//! Options a game adds to the settings menu.
//!
//! The framework menu has four options of its own. A game registers more with
//! [`RegisterSettingExt::register_setting`]; the settings screen of
//! [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) lists them after the
//! built-in ones, and [`SettingsPlugin`](super::SettingsPlugin) keeps their
//! values in the same `settings.json`.
//!
//! The framework stores, shows and saves the values. It never interprets
//! them: the game reads [`CustomSettings`] and reacts to [`SettingChanged`].
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::prelude::*;
//!
//! fn apply_chamfer(
//!     mut changed: MessageReader<SettingChanged>,
//!     settings: Res<CustomSettings>,
//!     mut mesh: ResMut<MeshConfig>,
//! ) {
//!     if changed.read().any(|change| change.key == "edge_chamfer") {
//!         let on = settings.bool("edge_chamfer").unwrap_or(true);
//!         mesh.edge_chamfer = on.then_some(0.1);
//!     }
//! }
//!
//! # #[cfg(feature = "ui")]
//! # fn main() {
//! App::new()
//!     .add_plugins(PauseMenuPlugin)
//!     .add_plugins(SettingsPlugin)
//!     .register_setting(SettingDef::toggle("edge_chamfer", "Edge chamfer", true))
//!     .register_setting(SettingDef::stepper("ui_scale", "UI scale", 0.5, 2.0, 0.25, 1.0))
//!     .add_systems(Update, apply_chamfer);
//! # }
//! # #[cfg(not(feature = "ui"))]
//! # fn main() {}
//! ```

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// The value of one game-defined option.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    /// Value of a toggle.
    Bool(bool),
    /// Value of a stepper.
    Number(f32),
}

/// What kind of control an option is, with its limits and default.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum SettingKind {
    /// On or off.
    Toggle {
        /// Value before the player changes it.
        default: bool,
    },
    /// A number changed in fixed steps between two limits.
    Stepper {
        /// Smallest value.
        min: f32,
        /// Largest value.
        max: f32,
        /// How much one press changes the value. Always positive.
        step: f32,
        /// Value before the player changes it, inside the limits.
        default: f32,
    },
}

/// One option a game adds to the settings menu.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingDef {
    key: String,
    label: String,
    kind: SettingKind,
}

impl SettingDef {
    /// An option that is on or off.
    ///
    /// `key` identifies the option in code and in the settings file; `label`
    /// is the text shown in the menu.
    pub fn toggle(key: impl Into<String>, label: impl Into<String>, default: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: SettingKind::Toggle { default },
        }
    }

    /// A number the player changes in steps of `step` between `min` and `max`.
    ///
    /// Limits given in the wrong order are swapped. A step that is not a
    /// positive finite number becomes `1.0`. Limits or a default that are not
    /// finite become `0.0`, and the default is moved inside the limits.
    pub fn stepper(
        key: impl Into<String>,
        label: impl Into<String>,
        min: f32,
        max: f32,
        step: f32,
        default: f32,
    ) -> Self {
        let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
        let (min, max) = (finite(min), finite(max));
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        let step = if step.is_finite() && step > 0.0 {
            step
        } else {
            1.0
        };
        Self {
            key: key.into(),
            label: label.into(),
            kind: SettingKind::Stepper {
                min,
                max,
                step,
                default: finite(default).clamp(min, max),
            },
        }
    }

    /// The identifier of the option.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The text shown in the menu.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The kind of control, with its limits and default.
    pub fn kind(&self) -> SettingKind {
        self.kind
    }

    /// The value the option has before the player changes it.
    pub fn default_value(&self) -> SettingValue {
        match self.kind {
            SettingKind::Toggle { default } => SettingValue::Bool(default),
            SettingKind::Stepper { default, .. } => SettingValue::Number(default),
        }
    }

    /// Returns `value` made valid for this option, or `None` when it is of
    /// the wrong kind or not a finite number. Numbers are moved inside the
    /// limits.
    fn accept(&self, value: SettingValue) -> Option<SettingValue> {
        match (self.kind, value) {
            (SettingKind::Toggle { .. }, SettingValue::Bool(_)) => Some(value),
            (SettingKind::Stepper { min, max, .. }, SettingValue::Number(number))
                if number.is_finite() =>
            {
                Some(SettingValue::Number(number.clamp(min, max)))
            }
            _ => None,
        }
    }
}

/// Written when the value of a game-defined option changes.
///
/// Sent by the settings menu when the player presses a control, by
/// [`SettingsPlugin`](super::SettingsPlugin) at startup for every option whose
/// saved value differs from its default, and by nothing else: a game that
/// calls [`CustomSettings::set`] itself decides whether to send it.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SettingChanged {
    /// Key of the option that changed.
    pub key: String,
}

/// The options a game registered and their current values.
///
/// Options keep the order in which they were registered, which is the order
/// of the menu. The resource exists once the first option is registered.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct CustomSettings {
    defs: Vec<SettingDef>,
    values: BTreeMap<String, SettingValue>,
}

impl CustomSettings {
    /// Adds an option with its default value. Registering a key again
    /// replaces its definition, keeps its place in the menu, and keeps the
    /// current value when it is still valid.
    pub fn register(&mut self, def: SettingDef) {
        let current = self.values.get(def.key()).copied();
        let value = current
            .and_then(|value| def.accept(value))
            .unwrap_or_else(|| def.default_value());
        self.values.insert(def.key.clone(), value);
        match self.defs.iter_mut().find(|known| known.key == def.key) {
            Some(known) => *known = def,
            None => self.defs.push(def),
        }
    }

    /// The registered options, in menu order.
    pub fn defs(&self) -> &[SettingDef] {
        &self.defs
    }

    /// The definition of one option.
    pub fn def(&self, key: &str) -> Option<&SettingDef> {
        self.defs.iter().find(|def| def.key == key)
    }

    /// The current value of an option, or `None` for an unknown key.
    pub fn value(&self, key: &str) -> Option<SettingValue> {
        self.values.get(key).copied()
    }

    /// The current value of a toggle, or `None` when the key is unknown or
    /// is not a toggle.
    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.value(key)? {
            SettingValue::Bool(value) => Some(value),
            SettingValue::Number(_) => None,
        }
    }

    /// The current value of a stepper, or `None` when the key is unknown or
    /// is not a stepper.
    pub fn number(&self, key: &str) -> Option<f32> {
        match self.value(key)? {
            SettingValue::Number(value) => Some(value),
            SettingValue::Bool(_) => None,
        }
    }

    /// Sets the value of an option. Returns `true` when the stored value
    /// changed.
    ///
    /// Nothing changes for an unknown key, a value of the wrong kind or a
    /// number that is not finite. A number outside the limits is moved to the
    /// nearest limit.
    pub fn set(&mut self, key: &str, value: SettingValue) -> bool {
        let Some(accepted) = self.def(key).and_then(|def| def.accept(value)) else {
            return false;
        };
        if self.values.get(key) == Some(&accepted) {
            return false;
        }
        self.values.insert(key.to_string(), accepted);
        true
    }

    /// Moves an option one step, as a press in the menu does. Returns `true`
    /// when the value changed.
    ///
    /// A toggle flips in either direction. A stepper adds or subtracts its
    /// step and stops at its limits.
    pub fn step(&mut self, key: &str, increase: bool) -> bool {
        let (Some(def), Some(current)) = (self.def(key), self.value(key)) else {
            return false;
        };
        let next = match (def.kind, current) {
            (SettingKind::Toggle { .. }, SettingValue::Bool(value)) => SettingValue::Bool(!value),
            (SettingKind::Stepper { step, .. }, SettingValue::Number(value)) => {
                SettingValue::Number(if increase { value + step } else { value - step })
            }
            _ => return false,
        };
        self.set(key, next)
    }

    /// The text the menu shows for the current value of an option: `On` or
    /// `Off` for a toggle, and a number with as many decimals as its step
    /// needs (at most three) for a stepper.
    pub fn display(&self, key: &str) -> Option<String> {
        let def = self.def(key)?;
        Some(display_value(def.kind, self.value(key)?))
    }

    /// The texts of the values at the ends of an option's range: `On` and
    /// `Off` for a toggle, the smallest and the largest number for a stepper.
    ///
    /// The menu reserves room for them, so the row keeps its width while the
    /// player changes the value. Empty for a key that was never registered.
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    pub(crate) fn widest_displays(&self, key: &str) -> Vec<String> {
        let Some(kind) = self.def(key).map(|def| def.kind) else {
            return Vec::new();
        };
        let ends = match kind {
            SettingKind::Toggle { .. } => [SettingValue::Bool(true), SettingValue::Bool(false)],
            SettingKind::Stepper { min, max, .. } => {
                [SettingValue::Number(min), SettingValue::Number(max)]
            }
        };
        ends.into_iter()
            .map(|value| display_value(kind, value))
            .collect()
    }

    /// The current value of every option, by key. This is what
    /// [`SettingsPlugin`](super::SettingsPlugin) writes to the file.
    pub fn values(&self) -> &BTreeMap<String, SettingValue> {
        &self.values
    }

    /// Replaces the values with those of `saved`, as read from a file.
    /// Returns the keys whose value changed, in menu order.
    ///
    /// A registered option that is missing from `saved`, or whose saved value
    /// is of the wrong kind or not finite, goes back to its default. Saved
    /// numbers are moved inside the limits. Keys of `saved` that are not
    /// registered are ignored.
    pub fn apply_saved(&mut self, saved: &BTreeMap<String, SettingValue>) -> Vec<String> {
        let mut changed = Vec::new();
        for def in &self.defs {
            let value = saved
                .get(def.key())
                .and_then(|value| def.accept(*value))
                .unwrap_or_else(|| def.default_value());
            if self.values.insert(def.key.clone(), value) != Some(value) {
                changed.push(def.key.clone());
            }
        }
        changed
    }
}

/// Adds [`register_setting`](Self::register_setting) to [`App`].
pub trait RegisterSettingExt {
    /// Adds a game-defined option to the settings menu.
    ///
    /// Creates [`CustomSettings`] when it is the first option and registers
    /// the [`SettingChanged`] message. It can be called before or after the
    /// pause menu and settings plugins are added, as long as it is before the
    /// app starts.
    fn register_setting(&mut self, def: SettingDef) -> &mut Self;
}

impl RegisterSettingExt for App {
    fn register_setting(&mut self, def: SettingDef) -> &mut Self {
        self.init_resource::<CustomSettings>();
        self.add_message::<SettingChanged>();
        self.world_mut()
            .resource_mut::<CustomSettings>()
            .register(def);
        self
    }
}

/// The text of one value of an option. See [`CustomSettings::display`].
fn display_value(kind: SettingKind, value: SettingValue) -> String {
    match (kind, value) {
        (_, SettingValue::Bool(true)) => "On".to_string(),
        (_, SettingValue::Bool(false)) => "Off".to_string(),
        (SettingKind::Stepper { step, .. }, SettingValue::Number(value)) => {
            let decimals = (0..3)
                .find(|&d| {
                    let scaled = step * 10f32.powi(d);
                    (scaled - scaled.round()).abs() < 1e-4
                })
                .unwrap_or(3);
            format!("{value:.*}", decimals as usize)
        }
        (_, SettingValue::Number(value)) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> CustomSettings {
        let mut settings = CustomSettings::default();
        settings.register(SettingDef::toggle("chamfer", "Edge chamfer", true));
        settings.register(SettingDef::stepper(
            "scale", "UI scale", 0.5, 2.0, 0.25, 1.0,
        ));
        settings
    }

    #[test]
    fn options_start_at_their_defaults_in_registration_order() {
        let settings = settings();

        let keys: Vec<_> = settings.defs().iter().map(SettingDef::key).collect();
        assert_eq!(keys, ["chamfer", "scale"]);
        assert_eq!(settings.bool("chamfer"), Some(true));
        assert_eq!(settings.number("scale"), Some(1.0));
    }

    #[test]
    fn a_value_is_read_only_as_its_own_kind() {
        let settings = settings();

        assert_eq!(settings.number("chamfer"), None);
        assert_eq!(settings.bool("scale"), None);
        assert_eq!(settings.bool("missing"), None);
        assert_eq!(settings.value("missing"), None);
    }

    #[test]
    fn a_toggle_flips_in_either_direction() {
        let mut settings = settings();

        assert!(settings.step("chamfer", true));
        assert_eq!(settings.bool("chamfer"), Some(false));
        assert!(settings.step("chamfer", true));
        assert_eq!(settings.bool("chamfer"), Some(true));
        assert!(settings.step("chamfer", false));
        assert_eq!(settings.bool("chamfer"), Some(false));
    }

    #[test]
    fn a_stepper_moves_by_its_step_and_stops_at_its_limits() {
        let mut settings = settings();

        assert!(settings.step("scale", true));
        assert_eq!(settings.number("scale"), Some(1.25));
        for _ in 0..10 {
            settings.step("scale", true);
        }
        assert_eq!(settings.number("scale"), Some(2.0));
        assert!(!settings.step("scale", true), "already at the upper limit");
        for _ in 0..10 {
            settings.step("scale", false);
        }
        assert_eq!(settings.number("scale"), Some(0.5));
    }

    #[test]
    fn set_rejects_wrong_kinds_unknown_keys_and_values_that_are_not_numbers() {
        let mut settings = settings();
        let before = settings.clone();

        assert!(!settings.set("chamfer", SettingValue::Number(1.0)));
        assert!(!settings.set("scale", SettingValue::Bool(true)));
        assert!(!settings.set("scale", SettingValue::Number(f32::NAN)));
        assert!(!settings.set("missing", SettingValue::Bool(true)));
        assert!(
            !settings.set("chamfer", SettingValue::Bool(true)),
            "same value"
        );

        assert_eq!(settings, before);
    }

    #[test]
    fn set_moves_a_number_inside_the_limits() {
        let mut settings = settings();

        assert!(settings.set("scale", SettingValue::Number(50.0)));

        assert_eq!(settings.number("scale"), Some(2.0));
    }

    #[test]
    fn a_stepper_definition_is_made_valid() {
        let def = SettingDef::stepper("k", "K", 10.0, 2.0, -1.0, f32::NAN);

        assert_eq!(
            def.kind(),
            SettingKind::Stepper {
                min: 2.0,
                max: 10.0,
                step: 1.0,
                default: 2.0,
            }
        );
    }

    #[test]
    fn widest_displays_are_the_ends_of_the_range() {
        let mut settings = CustomSettings::default();
        settings.register(SettingDef::toggle("chamfer", "Edge chamfer", true));
        settings.register(SettingDef::stepper("scale", "Scale", -1.5, 10.0, 0.5, 1.0));

        assert_eq!(settings.widest_displays("chamfer"), ["On", "Off"]);
        assert_eq!(settings.widest_displays("scale"), ["-1.5", "10.0"]);
        assert!(settings.widest_displays("missing").is_empty());
    }

    #[test]
    fn registering_a_key_again_keeps_its_place_and_a_valid_value() {
        let mut settings = settings();
        settings.set("scale", SettingValue::Number(1.5));

        settings.register(SettingDef::stepper("scale", "Scale", 1.0, 3.0, 0.5, 2.0));
        assert_eq!(settings.number("scale"), Some(1.5));
        assert_eq!(settings.def("scale").unwrap().label(), "Scale");

        settings.register(SettingDef::toggle("chamfer", "Chamfer", false));
        assert_eq!(
            settings.bool("chamfer"),
            Some(true),
            "still a valid toggle value"
        );

        settings.register(SettingDef::toggle("scale", "Scale on", false));
        assert_eq!(settings.bool("scale"), Some(false), "a number is not valid");
        let keys: Vec<_> = settings.defs().iter().map(SettingDef::key).collect();
        assert_eq!(keys, ["chamfer", "scale"]);
    }

    #[test]
    fn values_are_shown_as_on_off_or_with_the_decimals_of_the_step() {
        let mut settings = settings();
        settings.register(SettingDef::stepper("count", "Count", 0.0, 10.0, 1.0, 3.0));
        settings.register(SettingDef::stepper("fine", "Fine", 0.0, 1.0, 0.05, 0.5));

        assert_eq!(settings.display("chamfer").as_deref(), Some("On"));
        assert_eq!(settings.display("scale").as_deref(), Some("1.00"));
        assert_eq!(settings.display("count").as_deref(), Some("3"));
        assert_eq!(settings.display("fine").as_deref(), Some("0.50"));
        assert_eq!(settings.display("missing"), None);
    }

    #[test]
    fn saved_values_replace_the_current_ones_and_report_what_changed() {
        let mut settings = settings();
        let saved = BTreeMap::from([
            ("chamfer".to_string(), SettingValue::Bool(false)),
            ("scale".to_string(), SettingValue::Number(1.0)),
            ("removed_option".to_string(), SettingValue::Bool(true)),
        ]);

        let changed = settings.apply_saved(&saved);

        assert_eq!(changed, ["chamfer"]);
        assert_eq!(settings.bool("chamfer"), Some(false));
        assert_eq!(settings.value("removed_option"), None);
    }

    #[test]
    fn a_saved_value_that_cannot_be_used_falls_back_to_the_default() {
        let mut settings = settings();
        settings.set("scale", SettingValue::Number(1.5));
        let saved = BTreeMap::from([
            ("chamfer".to_string(), SettingValue::Number(3.0)),
            ("scale".to_string(), SettingValue::Number(99.0)),
        ]);

        settings.apply_saved(&saved);

        assert_eq!(settings.bool("chamfer"), Some(true), "wrong kind: default");
        assert_eq!(settings.number("scale"), Some(2.0), "out of range: limit");

        settings.apply_saved(&BTreeMap::new());
        assert_eq!(settings.number("scale"), Some(1.0), "missing: default");
    }

    #[test]
    fn values_keep_their_kind_in_json() {
        let json = serde_json::to_string(settings().values()).unwrap();
        assert_eq!(json, r#"{"chamfer":true,"scale":1.0}"#);

        let back: BTreeMap<String, SettingValue> = serde_json::from_str(&json).unwrap();
        assert_eq!(&back, settings().values());
    }

    #[test]
    fn register_setting_creates_the_resource_and_the_message() {
        let mut app = App::new();
        app.register_setting(SettingDef::toggle("chamfer", "Edge chamfer", true))
            .register_setting(SettingDef::toggle("other", "Other", false));

        assert_eq!(app.world().resource::<CustomSettings>().defs().len(), 2);
        assert!(app.world().contains_resource::<Messages<SettingChanged>>());
    }
}
