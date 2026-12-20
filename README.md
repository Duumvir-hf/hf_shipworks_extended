# hf_shipworks_extended

A Highfleet-Modloader mod for Steam 1.163 that adds parts to the shipworks palettes and adds custom part menus from `Modloader/config/Shipworks.json`.
It is a Rust rewrite of ShipworksExtended's part loader.

## Using

Put `hf_shipworks_extended.dll` in `Modloader/mods` and `Shipworks.json` in `Modloader/config`.

The config is re-read every time the shipworks is opened, so edits apply the next time the screen is entered.
An unknown part id is logged and skipped.
A missing or invalid config is logged and leaves the game's own palettes and custom menus untouched.

## Defining parts

For each of the 14 palettes, `LoadVanilla<X>` decides whether the vanilla parts are kept:

- `true`: the configured parts are appended to the game's own palette (extend).
- `false`: the game's palette is replaced by a fresh palette holding only the configured parts (replace).

`LoadVanilla` is a master switch: when `true`, every palette keeps its vanilla parts.
When it is `false` (or absent), each `LoadVanilla<X>` flag decides its own palette.

The list keys and their flags:

| List | Flag |
|---|---|
| `Hulls` | `LoadVanillaHulls` |
| `Armors` | `LoadVanillaArmors` |
| `Fuels` | `LoadVanillaFuels` |
| `Ammos` | `LoadVanillaAmmos` |
| `Legs` | `LoadVanillaLegs` |
| `Engines` | `LoadVanillaEngines` |
| `Guns` | `LoadVanillaGuns` |
| `Sensors` | `LoadVanillaSensors` |
| `Expendables` | `LoadVanillaExpendables` |
| `Crafts` | `LoadVanillaCrafts` |
| `Defences` | `LoadVanillaDefences` |
| `Generators` | `LoadVanillaGenerators` |
| `Quarters` | `LoadVanillaQuarters` |
| `Emergency` | `LoadVanillaEmergency` |

Example:

```json
{
	"LoadVanilla": true,
	"Hulls": [
		"HULL2x2_1"
	],
	"LoadVanillaEngines": false,
	"Engines": [
		"MDL_ENGINE_05"
	]
}
```

Unknown settings are logged as warnings and ignored.
The C++ mod's `Hooks` key is accepted and logged as unsupported in this build.

## Custom part menus

`CustomMenus` adds buttons to the constructor screen's palette row, each opening a flyout of its own parts:

```json
"CustomMenus": [
	{
		"Button": "ITEM_PAPERS",
		"Parts": [
			"MDL_QUARTERS_01",
			"MDL_QUARTERS_02",
			"MDL_GENERATOR_01",
			"MDL_GENERATOR_02"
		]
	}
]
```

- `Button` is an existing oid with a body prototype in `parts.seria` and a stats record in `OL.seria`; its own icon, label and sort position are used for the palette button.
- The mod injects the button into the in-memory constructor row at runtime; `Libraries/constructor.seria` is never edited.
- If a body with that oid is already present in the constructor library, it is reused instead of duplicated.
- `Parts` is the configured flyout list in order; unknown ids are logged and skipped.
- Custom menus are additive: the 14 vanilla `ITEM_*` button names are reserved and rejected, and duplicate `Button` entries are skipped.
- The palette row is widened to hold more than 14 buttons; the panel graphic behind it does not grow, so very large counts can reach the screen edges.
- Hover handling hooks `BottomMenu_` at its function entry; clicking a custom button is swallowed by inspecting the clicked GUI element's linked body (the shared GUI click dispatch protocol from mxtrnhf's CCU branch is used when this mod owns it, with a `HandleClick` call-site fallback when another mod already owns the `ClickFunc` entry).

## Building

```text
cargo test
cargo build --release
```

The DLL is `target/release/hf_shipworks_extended.dll`.

## License

MIT © 2026 Duumvir-hf.
