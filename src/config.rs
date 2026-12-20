//! `Modloader/config/Shipworks.json` — the part lists for the 14 shipworks palettes.
//!
//! The schema matches the C++ ShipworksExtended mod:
//!
//! - `LoadVanilla` keeps every palette's vanilla parts; when it is false (or absent) each palette
//!   is decided by its own `LoadVanilla<X>` flag.
//! - Keeping a palette's vanilla parts appends the configured list to the game's own palette.
//! - Clearing a palette's vanilla parts replaces that palette with a new node containing only the
//!   configured list.
//! - Every palette list is an array of `m_oid` strings; an unknown id is logged and skipped.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

pub(crate) const PATH: &str = "Modloader/config/Shipworks.json";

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

    /// Accepted from the C++ mod's configs and ignored in this build.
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
        if self.custom_menus.as_ref().is_some_and(not_empty) {
            warnings.push("\"CustomMenus\" is not supported in this build; ignored".to_owned());
        }
        if self.hooks.as_ref().is_some_and(not_empty) {
            warnings.push("\"Hooks\" is not supported in this build; ignored".to_owned());
        }

        warnings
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
                "CustomMenus": [{"Button": "ITEM_HULL"}],
                "Hooks": {"PartMenu": true}
            }"#,
        )
        .unwrap();

        assert_eq!(config.hulls, ["MDL_EXTRA"]);
        let warnings = config.warnings();
        assert!(warnings.iter().any(|line| line.contains("Typo")));
        assert!(warnings.iter().any(|line| line.contains("CustomMenus")));
        assert!(warnings.iter().any(|line| line.contains("Hooks")));
    }

    #[test]
    fn empty_legacy_sections_produce_no_warnings() {
        let config: Config = serde_json::from_str(r#"{"CustomMenus": [], "Hooks": {}}"#).unwrap();

        assert!(config.warnings().is_empty());
    }
}
