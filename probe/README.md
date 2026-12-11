# Phase-0 probe: which data types does a content mod accept?

A minimal content mod (`id = "terralith"`, `api = "0.2"`) containing **one**
example file of a single type at a time, generated from `upstream/` by
`probe/gen.sh <case>`. CI runs `cargo horizon-mod check` and
`cargo horizon-mod build` per case so the log shows exactly which type is
refused and with which message.

## Cases

| case | file copied from `upstream/` |
|---|---|
| `biome` | `data/terralith/worldgen/biome/alpha_islands.json` |
| `noise` | `data/terralith/worldgen/noise/amethyst/calcite.json` |
| `density_function` | `data/terralith/worldgen/density_function/overworld/arch/base.json` |
| `noise_settings` | `data/terralith/worldgen/noise_settings/all_skylands.json` |
| `configured_feature` | `data/terralith/worldgen/feature/alpha/clay_patch.json` (26.3 dir name) |
| `placed_feature` | `data/terralith/worldgen/placed_feature/alpha/clay_patch.json` |
| `carver` | `data/terralith/worldgen/carver/deep_ravine.json` |
| `structure` | `data/terralith/worldgen/structure/abandoned_camp/alpine_highlands.json` |
| `template_pool` | `data/terralith/worldgen/template_pool/abandoned_camp/tent/birch_taiga.json` |
| `processor_list` | `data/terralith/worldgen/processor_list/mage/ground.json` |
| `structure_set` | `data/terralith/worldgen/structure_set/abandoned_camps.json` |
| `material_rule` | `data/terralith/worldgen/material_rule/preliminary_surface.json` |
| `multi_noise_biome_source_parameter_list` | `data/terralith/worldgen/multi_noise_biome_source_parameter_list/all_skylands.json` (the two `lithostitched:*` keys are stripped for the probe only) |
| `world_preset` | `data/terralith/worldgen/world_preset/amplified_large_biomes.json` |
| `dimension_type` | `data/terralith/dimension_type/amplified_large_biomes.json` |
| `loot_table` | `data/terralith/loot_table/desert_outpost.json` |
| `tags` | `data/terralith/tags/worldgen/structure/mage_towers.json` |
| `predicate` | `data/terralith/predicate/terralith.json` |
| `function` | `data/terralith/function/setup.mcfunction` |
| `structure_nbt` | `data/terralith/structure/abandoned_camp/tent/alpine_highlands/3.nbt` |
| `minecraft_overwrite` | `data/minecraft/wolf_variant/ashen.json` (harmless cosmetic overwrite in the `minecraft` namespace) |

## Reading the result

- Green cell: `check` **and** `build` passed → the type is accepted by the
  package checks (still not proof the game applies it — see below).
- Red cell: at least one step failed → the type is refused; the failing step's
  message in that cell's log is the refusal reason. `build` is the decisive
  step: the docs say it "validates the content with the same checks the game
  uses".
- `check` on a content mod only re-runs the package rules (no `Cargo.toml`,
  no compile), so a red `check` with a green `build` points at a manifest or
  package-rule problem, not at the data type.

## Caveats

- One file per case: cross-references to other Terralith files are left
  dangling on purpose. A failure that names a *missing id* is a reference
  problem, not a type rejection — read the message before concluding.
- The CI validates the package; it does **not** prove the game applies the
  worldgen. That is only visible in-game.

## Sources

- Content-mod layout and fence: `docs/modding/src/how-to/content-mods.md`
- Install/tool commands: `docs/modding/src/start/first-content-mod.md`
- Manifest fields: `crates/cargo-horizon-mod/template/content/horizon-mod.toml`
- `check`/`build` behavior: `crates/cargo-horizon-mod/src/main.rs`,
  `crates/cargo-horizon-mod/src/sdk_cmds.rs`
- (all from `horizon-rust/horizon` @ main, fetched 2026-12-11)
