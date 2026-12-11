# mod API: toggle worldgen data from mod settings (content-mod option overlays)

Repo: https://github.com/horizon-rust/horizon (create with the command at the bottom)

## What is needed

A supported way for a **content mod** to ship optional worldgen/data variants that the player can turn on/off (server-side), i.e. a data equivalent of Lithostitched/Fabric `fabric:load_conditions` overlays — or load conditions that cover worldgen readers.

## Why

Terralith's Fabric package carries 38 overlay files (`disable.<option>/`, `enable.<option>/`) selected at load time by `pack.mcmeta` conditions (`terralith:config`) from the mod's config screen. On Horizon:

- Config files and settings exist but require code: `Hooks::register_configs` / `Registrar::register_setting` (`docs/modding/src/how-to/mod-settings.md`) — a content mod has neither.
- `neoforge:conditions` works only for its documented readers (`docs/modding/src/how-to/items/conditional-data.md`: recipes, loot tables, item modifiers, predicates, enchantments, jukebox songs, instruments, damage types, advancements, synchronized registry JSON, world-table tags, data maps) — **worldgen files (biomes, features, structures, tags used by worldgen) are not readers**, so a condition cannot gate them.
- `neoforge:mod_loaded` cannot express "my own option is off" for a single content mod.
- Separate full-variant `.hmod`s would each need the `terralith` namespace, and the namespace fence allows only one on-mod per namespace (`docs/modding/src/start/installing.md`), so variants must be mutually exclusive whole-mod copies — 2^7 combinations for Terralith's options.

Concrete cases (defaults in brackets): `disable.custom_structures` [on], `disable.fog_tweaks` [on], `disable.intro_message` [on], `disable.skylands` [on], `disable.terrain_slabs` [on], `enable.recipe_changes` [off], `enable.vanilla_stone_gen` [off].

## Ask

Either (a) extend the `neoforge:conditions` evaluator to the worldgen/biome/structure/feature/tag readers, with a built-in condition for a mod's own setting key readable by content mods, or (b) document an official content-mod mechanism for option overlays (one flag file per option, applied at world load).

```sh
gh issue create --repo horizon-rust/horizon \
  --title "mod API: toggle worldgen data from mod settings (content-mod option overlays)" \
  --body-file issues/mod-api-worldgen-option-toggles.md
```
