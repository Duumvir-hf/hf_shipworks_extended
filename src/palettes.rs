//! The 14 shipworks palettes: slot address, node name, config key and vanilla flag.
//!
//! The order matches the game's own `DefineEditorParts` because it is also the order the
//! popup menus appear in. Keep the table in step with `Config::palette_parts` /
//! `Config::palette_keeps_vanilla`.

/// First palette slot (`EDITOR_LIBRARY_HULL`); the other 13 follow at `SLOT_STRIDE`.
#[cfg(feature = "1_151")]
pub(crate) const SLOTS_BASE: usize = 0x1_4038_d420;
#[cfg(not(feature = "1_151"))]
pub(crate) const SLOTS_BASE: usize = 0x1_403b_d400;

/// Byte distance between two consecutive palette slot globals.
pub(crate) const SLOT_STRIDE: usize = 0x18;

const fn slot(index: usize) -> usize {
    SLOTS_BASE + index * SLOT_STRIDE
}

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
        slot: slot(0),
        node_name: "EDITOR_LIBRARY_HULL",
        json_key: "Hulls",
        vanilla_flag: "LoadVanillaHulls",
    },
    Palette {
        slot: slot(1),
        node_name: "EDITOR_LIBRARY_ARMOR",
        json_key: "Armors",
        vanilla_flag: "LoadVanillaArmors",
    },
    Palette {
        slot: slot(2),
        node_name: "EDITOR_LIBRARY_FUEL",
        json_key: "Fuels",
        vanilla_flag: "LoadVanillaFuels",
    },
    Palette {
        slot: slot(3),
        node_name: "EDITOR_LIBRARY_AMMO",
        json_key: "Ammos",
        vanilla_flag: "LoadVanillaAmmos",
    },
    Palette {
        slot: slot(4),
        node_name: "EDITOR_LIBRARY_LEG",
        json_key: "Legs",
        vanilla_flag: "LoadVanillaLegs",
    },
    Palette {
        slot: slot(5),
        node_name: "EDITOR_LIBRARY_ENGINES",
        json_key: "Engines",
        vanilla_flag: "LoadVanillaEngines",
    },
    Palette {
        slot: slot(6),
        node_name: "EDITOR_LIBRARY_GUNS",
        json_key: "Guns",
        vanilla_flag: "LoadVanillaGuns",
    },
    Palette {
        slot: slot(7),
        node_name: "EDITOR_LIBRARY_SENSORS",
        json_key: "Sensors",
        vanilla_flag: "LoadVanillaSensors",
    },
    Palette {
        slot: slot(8),
        node_name: "EDITOR_LIBRARY_EXPENDABLES",
        json_key: "Expendables",
        vanilla_flag: "LoadVanillaExpendables",
    },
    Palette {
        slot: slot(9),
        node_name: "EDITOR_LIBRARY_CRAFTS",
        json_key: "Crafts",
        vanilla_flag: "LoadVanillaCrafts",
    },
    Palette {
        slot: slot(10),
        node_name: "EDITOR_LIBRARY_DEFENCE",
        json_key: "Defences",
        vanilla_flag: "LoadVanillaDefences",
    },
    Palette {
        slot: slot(11),
        node_name: "EDITOR_LIBRARY_GENERATORS",
        json_key: "Generators",
        vanilla_flag: "LoadVanillaGenerators",
    },
    // The game names the quarters node EDITOR_LIBRARY_GENERATORS too (vanilla copy-paste); the
    // name is only a label, so it is kept identical.
    Palette {
        slot: slot(12),
        node_name: "EDITOR_LIBRARY_GENERATORS",
        json_key: "Quarters",
        vanilla_flag: "LoadVanillaQuarters",
    },
    Palette {
        slot: slot(13),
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
            assert_eq!(palette.slot, SLOTS_BASE + index * SLOT_STRIDE);
        }
    }

    #[test]
    fn the_slot_base_is_the_compiled_targets_hull_slot() {
        assert_eq!(ALL[0].slot, crate::game::HULL_SLOT);
        #[cfg(feature = "1_151")]
        assert_eq!(SLOTS_BASE, 0x14038d420);
        #[cfg(not(feature = "1_151"))]
        assert_eq!(SLOTS_BASE, 0x1403bd400);
    }
}
