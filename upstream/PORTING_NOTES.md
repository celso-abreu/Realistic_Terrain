# Terralith 2.6.5 (26.3, Fabric): pacote mínimo para portar ao Horizon

Origem: Terralith_26_3_v2_6_5_26_3_jar_FABRIC.zip (conteúdo do .jar). Licença MIT (license.txt). Autores: Starmute, catter1, Apollo, TheKingWhale (veja fabric.mod.json).

## O que está aqui
- `data/terralith/`, `data/minecraft/` (sobrescritas do jogo base), `data/c/` (tags comuns).
- `disable.*/` e `enable.*/`: overlays das opções. `pack.mcmeta` mapeia cada pasta à opção (condição `terralith:config`).
- `assets/terralith/lang/`: só en_us e pt_br.
- `fabric.mod.json` (metadados e dependências), `license.txt`, `pack.png` (512x512, serve de ícone).

## Padrão das opções (extraído de ConfigState.java, já removido)
custom_structures=true, fog_tweaks=true, intro_message=true, skylands=true, terrain_slabs=true, vanilla_stone_gen=false, recipe_changes=false.
Regra: `disable.X` só se aplica quando X=false; `enable.X` só se aplica quando X=true. No padrão, vale apenas o conteúdo base.

## Dependência
Lithostitched >= 1.8.0. Referências encontradas em `data/minecraft/dimension/overworld.json` e `data/minecraft/worldgen/multi_noise_biome_source_parameter_list/overworld.json` (chaves `lithostitched:*`), e em `disable.fog_tweaks/` e `disable.skylands/` (pastas `lithostitched/`).

## Removido (útil só para o Fabric ou irrelevante)
- Java (9 arquivos: config, tela de config, ModMenu, entrypoint). Sem mixins (lista vazia).
- META-INF, .vscode, spyglass.json, pack.mcmeta.bak, terralith.mixins.json, patrons.txt.
- Integrações de outros mods: data/tectonic, data/ivp, data/sereneseasons, data/biome_tag_villagers (nada no resto referencia esses namespaces).
- 18 arquivos `.json.disabled` (estruturas abandoned_camp desativadas pelos autores).
- `funny_cave_meme_2.txt` e `rtp_testing.mcfunction`.
- 22 traduções (restam en_us e pt_br).
Tudo isso pode ser recuperado do zip original.
