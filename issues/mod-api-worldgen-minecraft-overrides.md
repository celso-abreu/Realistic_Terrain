# mod API: content-mod path for data/minecraft worldgen overrides (noise_settings, density_function, multi_noise, dimension)

Repo: https://github.com/horizon-rust/horizon (create with the command at the bottom)

## What is needed

A documented way for a **content mod** to supply worldgen files that currently only work under `data/minecraft/`, so a datapack-style terrain port like Terralith can keep its terrain overrides without native code:

- `data/minecraft/worldgen/noise_settings/*` (Terralith ships 2)
- `data/minecraft/worldgen/density_function/**`, `noise/**`, `material_rule/**`
- `data/minecraft/worldgen/multi_noise_biome_source_parameter_list/overworld.json`
- `data/minecraft/dimension/overworld.json` (inline `biome_source` with the mod's climate points)

## Why

Porting Terralith 2.6.5 (Fabric datapack) to a content mod with id `terralith`: the package checks refuse every non-tag file in the `minecraft` namespace:

```
error: data/minecraft/wolf_variant/ashen.json: a mod adds files in its own namespaces
(data/terralith/ and those listed in namespaces), to vanilla and convention (c) tags,
to the villagers' work-block tags (data/horizon/tags/block/villager_secondary_poi/<job>.json,
<job> of [a-z0-9_]), or to vanilla's atlases
```

Observed with `cargo horizon-mod check`/`build`, probe run 48795203064 (probe case `minecraft_overwrite`), workflow `probe` of celso-abreu/Realistic_Terrain.

A world data pack can carry these files (`docs/datapack-upgrade.md`: Horizon applies most of a data pack's world generation, including dimensions), but a `.hmod` mod cannot, and asking every player to also install a world datapack is not equivalent.

## Alternatives already checked

- Native chunk generator / biome source / density function type (`docs/modding/src/how-to/world/dimension-shape.md`): possible, but requires code for what is pure data (and biome sources/chunk generators are not on wasm).
- `Registrar::declare_biome_region` (`docs/modding/src/how-to/content-mods/biome-regions.md`): injects biomes into the Overworld/Nether, not noise settings / density functions / the dimension JSON.

A content-mod path (owned-namespace equivalents, a fence exception, or documented `horizon:` modifier files) would let datapack-style terrain ports ship as content mods.

```sh
gh issue create --repo horizon-rust/horizon \
  --title "mod API: content-mod path for data/minecraft worldgen overrides (noise_settings, density_function, multi_noise, dimension)" \
  --body-file issues/mod-api-worldgen-minecraft-overrides.md
```
