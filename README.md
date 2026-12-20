# hf_shipworks_extended

A Highfleet-Modloader mod for Steam 1.163 that adds parts to the shipworks palettes from `Modloader/config/Shipworks.json`.
It is a Rust rewrite of ShipworksExtended's part loader.

## Using

Put `hf_shipworks_extended.dll` in `Modloader/mods` and `Shipworks.json` in `Modloader/config`.

The config is re-read every time the shipworks is opened, so edits apply the next time the screen is entered.
An unknown part id is logged and skipped.
A missing or invalid config is logged and leaves the game's own palettes untouched.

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
The C++ mod's `CustomMenus` and `Hooks` keys are accepted and logged as unsupported in this build.

## Building

```text
cargo test
cargo build --release
```

The DLL is `target/release/hf_shipworks_extended.dll`.

## License

MIT © 2026 Duumvir-hf.
