//! The 14 shipworks palettes: slot address, node name, config key and vanilla flag.
//!
//! The order matches the game's own `DefineEditorParts` because it is also the order the
//! popup menus appear in. Keep the table in step with `Config::palette_parts` /
//! `Config::palette_keeps_vanilla`.

pub(crate) struct Palette {
    /// Address of the palette's `Node*` global (the smart-ref `Link` sits 8 bytes before it).
    pub slot: usize,
    /// Name the game gives the palette node.
    pub node_name: &'static str,
    /// Array key in `Shipworks.json`.
    pub json_key: &'static str,
    /// Per-palette "keep vanilla parts" flag in `Shipworks.json`.
    pub vanilla_flag: &'static str,
}

pub(crate) const ALL: [Palette; 14] = [
    Palette {
        slot: 0x1_403b_d400,
        node_name: "EDITOR_LIBRARY_HULL",
        json_key: "Hulls",
        vanilla_flag: "LoadVanillaHulls",
    },
    Palette {
        slot: 0x1_403b_d418,
        node_name: "EDITOR_LIBRARY_ARMOR",
        json_key: "Armors",
        vanilla_flag: "LoadVanillaArmors",
    },
    Palette {
        slot: 0x1_403b_d430,
        node_name: "EDITOR_LIBRARY_FUEL",
        json_key: "Fuels",
        vanilla_flag: "LoadVanillaFuels",
    },
    Palette {
        slot: 0x1_403b_d448,
        node_name: "EDITOR_LIBRARY_AMMO",
        json_key: "Ammos",
        vanilla_flag: "LoadVanillaAmmos",
    },
    Palette {
        slot: 0x1_403b_d460,
        node_name: "EDITOR_LIBRARY_LEG",
        json_key: "Legs",
        vanilla_flag: "LoadVanillaLegs",
    },
    Palette {
        slot: 0x1_403b_d478,
        node_name: "EDITOR_LIBRARY_ENGINES",
        json_key: "Engines",
        vanilla_flag: "LoadVanillaEngines",
    },
    Palette {
        slot: 0x1_403b_d490,
        node_name: "EDITOR_LIBRARY_GUNS",
        json_key: "Guns",
        vanilla_flag: "LoadVanillaGuns",
    },
    Palette {
        slot: 0x1_403b_d4a8,
        node_name: "EDITOR_LIBRARY_SENSORS",
        json_key: "Sensors",
        vanilla_flag: "LoadVanillaSensors",
    },
    Palette {
        slot: 0x1_403b_d4c0,
        node_name: "EDITOR_LIBRARY_EXPENDABLES",
        json_key: "Expendables",
        vanilla_flag: "LoadVanillaExpendables",
    },
    Palette {
        slot: 0x1_403b_d4d8,
        node_name: "EDITOR_LIBRARY_CRAFTS",
        json_key: "Crafts",
        vanilla_flag: "LoadVanillaCrafts",
    },
    Palette {
        slot: 0x1_403b_d4f0,
        node_name: "EDITOR_LIBRARY_DEFENCE",
        json_key: "Defences",
        vanilla_flag: "LoadVanillaDefences",
    },
    Palette {
        slot: 0x1_403b_d508,
        node_name: "EDITOR_LIBRARY_GENERATORS",
        json_key: "Generators",
        vanilla_flag: "LoadVanillaGenerators",
    },
    // The game names the quarters node EDITOR_LIBRARY_GENERATORS too (vanilla copy-paste); the
    // name is only a label, so it is kept identical.
    Palette {
        slot: 0x1_403b_d520,
        node_name: "EDITOR_LIBRARY_GENERATORS",
        json_key: "Quarters",
        vanilla_flag: "LoadVanillaQuarters",
    },
    Palette {
        slot: 0x1_403b_d538,
        node_name: "EDITOR_LIBRARY_EMERGENCY",
        json_key: "Emergency",
        vanilla_flag: "LoadVanillaEmergency",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slots_are_the_14_consecutive_globals() {
        for (index, palette) in ALL.iter().enumerate() {
            assert_eq!(palette.slot, 0x1_403b_d400 + index * 0x18);
        }
    }
}
