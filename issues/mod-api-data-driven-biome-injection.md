# mod API: data-driven biome injection into a vanilla dimension (content mod)

Repo: https://github.com/horizon-rust/horizon (create with the command at the bottom)

## What is needed

A data-driven way for a **content mod** to place its biomes into a vanilla dimension's biome source (Overworld/Nether multi-noise), without code. The Fabric ecosystem answer is Lithostitched's `biome_injector` (e.g. Terralith ships `lithostitched:replace_fully` files); NeoForge mods use TerraBlender-style region injection.

## Why

Porting Terralith 2.6.5 to content mod `terralith`: the mod's 95 biomes port fine (`data/terralith/worldgen/biome/*.json` builds and passes the package check — probe run 48793154939), but nothing in the package can put them into `minecraft:overworld`'s climate layout:

- `docs/modding/src/how-to/content-mods.md`: "A mod biome appears in the world only where a dimension's biome source or a worldgen file uses it."
- The files that did this in Fabric (`data/minecraft/dimension/overworld.json`, `data/minecraft/worldgen/multi_noise_biome_source_parameter_list/overworld.json`) are refused by the namespace fence (see companion issue on `data/minecraft` overrides).
- The documented injection API, `Registrar::declare_biome_region` (`docs/modding/src/how-to/content-mods/biome-regions.md`), requires a native or Wasm mod — content mods cannot use it.

Result: a content-only Terralith ships biomes that never generate.

## Ask

Either a `data/<ns>/` file form of a biome region / biome injector (parsed with the same rules as `declare_biome_region`: dimension key, weight, climate points), or an explicit statement that content mods are not meant to inject biomes and the supported route is `declare_biome_region` in a code mod (then this issue can be closed as "use code").

```sh
gh issue create --repo horizon-rust/horizon \
  --title "mod API: data-driven biome injection into a vanilla dimension (content mod)" \
  --body-file issues/mod-api-data-driven-biome-injection.md
```
