//! `Modloader/config/Shipworks.json` — the part lists for the 14 shipworks palettes and the
//! custom palette menus.
//!
//! The schema matches the C++ ShipworksExtended mod:
//!
//! - `LoadVanilla` keeps every palette's vanilla parts; when it is false (or absent) each palette
//!   is decided by its own `LoadVanilla<X>` flag.
//! - Keeping a palette's vanilla parts appends the configured list to the game's own palette.
//! - Clearing a palette's vanilla parts replaces that palette with a new node containing only the
//!   configured list.
//! - Every palette list is an array of `m_oid` strings; an unknown id is logged and skipped.
//! - `CustomMenus` is an array of `{ "Button": "<oid>", "Parts": ["<oid>", ...] }` entries that add
//!   a palette button opening a configured part list.

use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use serde_json::Value;

pub(crate) const PATH: &str = "Modloader/config/Shipworks.json";

/// The 14 palette buttons the game hardcodes in `BottomMenu_` and `ClickFunc`. A custom menu
/// cannot reuse one of these names without overriding vanilla, which this mod does not do.
const VANILLA_BUTTONS: [&str; 14] = [
    "ITEM_HULL",
    "ITEM_ARMOR",
    "ITEM_FUEL",
    "ITEM_AMMO",
    "ITEM_LEG",
    "ITEM_ENGINES",
    "ITEM_GUNS",
    "ITEM_SENSORS",
    "ITEM_EXPENDABLES",
    "ITEM_CRAFTS",
    "ITEM_DEFENCE",
    "ITEM_GENERATORS",
    "ITEM_QUARTERS",
    "ITEM_EMERGENCY",
];

/// One validated `CustomMenus` entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CustomMenu {
    /// Existing part/item oid reused as the palette button (its icon, label and sort position
    /// come from its own stats).
    pub button: String,
    /// Parts offered by the flyout, in order.
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct Config {
    /// Keep the vanilla parts in every palette, whatever the per-palette flags say.
    #[serde(rename = "LoadVanilla")]
    pub load_vanilla: bool,

    #[serde(rename = "LoadVanillaHulls")]
    pub load_vanilla_hulls: bool,
    #[serde(rename = "LoadVanillaArmors")]
    pub load_vanilla_armors: bool,
    #[serde(rename = "LoadVanillaFuels")]
    pub load_vanilla_fuels: bool,
    #[serde(rename = "LoadVanillaAmmos")]
    pub load_vanilla_ammos: bool,
    #[serde(rename = "LoadVanillaLegs")]
    pub load_vanilla_legs: bool,
    #[serde(rename = "LoadVanillaEngines")]
    pub load_vanilla_engines: bool,
    #[serde(rename = "LoadVanillaGuns")]
    pub load_vanilla_guns: bool,
    #[serde(rename = "LoadVanillaSensors")]
    pub load_vanilla_sensors: bool,
    #[serde(rename = "LoadVanillaExpendables")]
    pub load_vanilla_expendables: bool,
    #[serde(rename = "LoadVanillaCrafts")]
    pub load_vanilla_crafts: bool,
    #[serde(rename = "LoadVanillaDefences")]
    pub load_vanilla_defences: bool,
    #[serde(rename = "LoadVanillaGenerators")]
    pub load_vanilla_generators: bool,
    #[serde(rename = "LoadVanillaQuarters")]
    pub load_vanilla_quarters: bool,
    #[serde(rename = "LoadVanillaEmergency")]
    pub load_vanilla_emergency: bool,

    #[serde(rename = "Hulls")]
    pub hulls: Vec<String>,
    #[serde(rename = "Armors")]
    pub armors: Vec<String>,
    #[serde(rename = "Fuels")]
    pub fuels: Vec<String>,
    #[serde(rename = "Ammos")]
    pub ammos: Vec<String>,
    #[serde(rename = "Legs")]
    pub legs: Vec<String>,
    #[serde(rename = "Engines")]
    pub engines: Vec<String>,
    #[serde(rename = "Guns")]
    pub guns: Vec<String>,
    #[serde(rename = "Sensors")]
    pub sensors: Vec<String>,
    #[serde(rename = "Expendables")]
    pub expendables: Vec<String>,
    #[serde(rename = "Crafts")]
    pub crafts: Vec<String>,
    #[serde(rename = "Defences")]
    pub defences: Vec<String>,
    #[serde(rename = "Generators")]
    pub generators: Vec<String>,
    #[serde(rename = "Quarters")]
    pub quarters: Vec<String>,
    #[serde(rename = "Emergency")]
    pub emergency: Vec<String>,

    /// Validated by [`Config::custom_menus`] so one bad entry does not discard the others.
    #[serde(rename = "CustomMenus")]
    pub custom_menus: Option<Value>,
    /// Accepted from the C++ mod's configs and ignored in this build.
    #[serde(rename = "Hooks")]
    pub hooks: Option<Value>,

    /// Settings this build does not know.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

impl Config {
    /// True when the palette at `index` keeps the game's own vanilla parts.
    pub(crate) fn palette_keeps_vanilla(&self, index: usize) -> bool {
        self.load_vanilla
            || match index {
                0 => self.load_vanilla_hulls,
                1 => self.load_vanilla_armors,
                2 => self.load_vanilla_fuels,
                3 => self.load_vanilla_ammos,
                4 => self.load_vanilla_legs,
                5 => self.load_vanilla_engines,
                6 => self.load_vanilla_guns,
                7 => self.load_vanilla_sensors,
                8 => self.load_vanilla_expendables,
                9 => self.load_vanilla_crafts,
                10 => self.load_vanilla_defences,
                11 => self.load_vanilla_generators,
                12 => self.load_vanilla_quarters,
                13 => self.load_vanilla_emergency,
                _ => true,
            }
    }

    /// The configured extra part ids of the palette at `index`.
    pub(crate) fn palette_parts(&self, index: usize) -> &[String] {
        match index {
            0 => &self.hulls,
            1 => &self.armors,
            2 => &self.fuels,
            3 => &self.ammos,
            4 => &self.legs,
            5 => &self.engines,
            6 => &self.guns,
            7 => &self.sensors,
            8 => &self.expendables,
            9 => &self.crafts,
            10 => &self.defences,
            11 => &self.generators,
            12 => &self.quarters,
            13 => &self.emergency,
            _ => &[],
        }
    }

    /// Everything worth a log line about this config's shape, besides the part lists themselves.
    pub(crate) fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        for key in self.unknown.keys() {
            warnings.push(format!("unknown setting \"{key}\""));
        }
        if self.hooks.as_ref().is_some_and(not_empty) {
            warnings.push("\"Hooks\" is not supported in this build; ignored".to_owned());
        }

        warnings
    }

    /// Validates `CustomMenus`, returning the usable menus and one warning per skipped entry.
    ///
    /// A bad entry is skipped without discarding the entries around it, matching the C++ mod.
    pub(crate) fn custom_menus(&self) -> (Vec<CustomMenu>, Vec<String>) {
        let mut menus = Vec::new();
        let mut warnings = Vec::new();

        let Some(value) = &self.custom_menus else {
            return (menus, warnings);
        };
        let Value::Array(entries) = value else {
            warnings.push("\"CustomMenus\" must be an array; ignored".to_owned());
            return (menus, warnings);
        };

        let mut seen = HashSet::new();
        for entry in entries {
            let Some(object) = entry.as_object() else {
                warnings.push(
                    "\"CustomMenus\" contains something that is not an object; skipped".to_owned(),
                );
                continue;
            };

            let button = match object.get("Button").and_then(Value::as_str) {
                Some(button) if !button.is_empty() => button,
                _ => {
                    warnings.push("a custom menu has no \"Button\" part id; skipped".to_owned());
                    continue;
                }
            };
            if VANILLA_BUTTONS.contains(&button) {
                warnings.push(format!(
                    "custom menu \"{button}\" uses a vanilla palette button; skipped"
                ));
                continue;
            }
            if !seen.insert(button.to_owned()) {
                warnings.push(format!(
                    "custom menu \"{button}\" is listed more than once; the later entry was skipped"
                ));
                continue;
            }

            let mut parts = Vec::new();
            match object.get("Parts") {
                None => {}
                Some(Value::Array(items)) => {
                    for part in items {
                        match part.as_str() {
                            Some(oid) => parts.push(oid.to_owned()),
                            None => warnings.push(format!(
                                "the \"Parts\" of custom menu \"{button}\" contain something that \
                                 is not a part id; skipped"
                            )),
                        }
                    }
                }
                Some(_) => {
                    warnings.push(format!(
                        "the \"Parts\" of custom menu \"{button}\" must be an array; menu skipped"
                    ));
                    continue;
                }
            }
            if parts.is_empty() {
                warnings.push(format!("custom menu \"{button}\" has no parts; skipped"));
                continue;
            }

            menus.push(CustomMenu {
                button: button.to_owned(),
                parts,
            });
        }

        (menus, warnings)
    }
}

fn not_empty(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Array(items) => !items.is_empty(),
        Value::Object(items) => !items.is_empty(),
        _ => true,
    }
}

/// Reads and parses the config. A missing or broken file is an error; the caller leaves the
/// game's palettes untouched.
pub(crate) fn load() -> Result<Config, String> {
    let text =
        std::fs::read_to_string(PATH).map_err(|error| format!("cannot read {PATH}: {error}"))?;
    // A UTF-8 BOM is not valid JSON.
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).map_err(|error| format!("{PATH} is not valid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_empty_and_replace_every_palette() {
        let config = Config::default();

        assert!(config.warnings().is_empty());
        for index in 0..14 {
            assert!(!config.palette_keeps_vanilla(index), "palette {index}");
            assert!(config.palette_parts(index).is_empty(), "palette {index}");
        }
        let (menus, warnings) = config.custom_menus();
        assert!(menus.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn every_palette_key_and_flag_maps_to_its_own_index() {
        let keys = [
            "Hulls",
            "Armors",
            "Fuels",
            "Ammos",
            "Legs",
            "Engines",
            "Guns",
            "Sensors",
            "Expendables",
            "Crafts",
            "Defences",
            "Generators",
            "Quarters",
            "Emergency",
        ];
        let flags = [
            "LoadVanillaHulls",
            "LoadVanillaArmors",
            "LoadVanillaFuels",
            "LoadVanillaAmmos",
            "LoadVanillaLegs",
            "LoadVanillaEngines",
            "LoadVanillaGuns",
            "LoadVanillaSensors",
            "LoadVanillaExpendables",
            "LoadVanillaCrafts",
            "LoadVanillaDefences",
            "LoadVanillaGenerators",
            "LoadVanillaQuarters",
            "LoadVanillaEmergency",
        ];

        let mut json = String::from("{\"LoadVanilla\": false");
        for (index, (key, flag)) in keys.iter().zip(flags.iter()).enumerate() {
            json.push_str(&format!(",\"{flag}\": true,\"{key}\": [\"PART_{index}\"]"));
        }
        json.push('}');

        let config: Config = serde_json::from_str(&json).unwrap();

        assert!(config.warnings().is_empty());
        for (index, key) in keys.iter().enumerate() {
            assert_eq!(
                config.palette_parts(index),
                [format!("PART_{index}")],
                "list {key}"
            );
            assert!(config.palette_keeps_vanilla(index), "flag {index}");
        }
    }

    #[test]
    fn load_vanilla_overrides_every_palette_flag() {
        let config: Config =
            serde_json::from_str(r#"{"LoadVanilla": true, "LoadVanillaHulls": false}"#).unwrap();

        for index in 0..14 {
            assert!(config.palette_keeps_vanilla(index), "palette {index}");
        }
    }

    #[test]
    fn unknown_and_legacy_keys_are_warned_and_do_not_fail_the_file() {
        let config: Config = serde_json::from_str(
            r#"{
                "LoadVanilla": true,
                "Hulls": ["MDL_EXTRA"],
                "Typo": 1,
                "Hooks": {"PartMenu": true}
            }"#,
        )
        .unwrap();

        assert_eq!(config.hulls, ["MDL_EXTRA"]);
        let warnings = config.warnings();
        assert!(warnings.iter().any(|line| line.contains("Typo")));
        assert!(warnings.iter().any(|line| line.contains("Hooks")));
    }

    #[test]
    fn custom_menus_parse_and_keep_valid_entries() {
        let config: Config = serde_json::from_str(
            r#"{
                "CustomMenus": [
                    { "Button": "ITEM_PAPERS", "Parts": ["MDL_QUARTERS_01", "MDL_GENERATOR_01"] },
                    { "Button": "ITEM_HULL", "Parts": ["MDL_QUARTERS_01"] },
                    { "Button": "ITEM_PAPERS", "Parts": ["MDL_QUARTERS_02"] },
                    { "Button": "ITEM_EMPTY", "Parts": [] },
                    { "Button": "ITEM_BAD", "Parts": ["MDL_QUARTERS_01", 7] },
                    { "Parts": ["MDL_QUARTERS_01"] },
                    "not an object"
                ]
            }"#,
        )
        .unwrap();

        let (menus, warnings) = config.custom_menus();
        assert_eq!(
            menus,
            vec![
                CustomMenu {
                    button: "ITEM_PAPERS".to_owned(),
                    parts: vec!["MDL_QUARTERS_01".to_owned(), "MDL_GENERATOR_01".to_owned()],
                },
                CustomMenu {
                    button: "ITEM_BAD".to_owned(),
                    parts: vec!["MDL_QUARTERS_01".to_owned()],
                },
            ]
        );
        assert_eq!(warnings.len(), 6);
        assert!(warnings.iter().any(|line| line.contains("ITEM_HULL")));
        assert!(warnings.iter().any(|line| line.contains("more than once")));
        assert!(warnings.iter().any(|line| line.contains("no parts")));
    }

    #[test]
    fn a_non_array_custom_menus_value_is_warned_and_ignored() {
        let config: Config = serde_json::from_str(r#"{"CustomMenus": {}}"#).unwrap();

        let (menus, warnings) = config.custom_menus();
        assert!(menus.is_empty());
        assert!(warnings
            .iter()
            .any(|line| line.contains("must be an array")));
    }
}
