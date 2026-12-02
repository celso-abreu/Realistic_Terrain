# Notas de trabalho — Realistic Terrain (Horizon Native Mod)

> Diário de bordo da estruturação deste repositório. Em **português**, porque é
> o idioma do pedido. Registre aqui cada mudança, cada decisão e cada pendência,
> para que as próximas sessões saibam exatamente onde o projeto está.

- **Data da estruturação inicial:** 30 de novembro de 2026
- **Branch de trabalho:** `arena/621f517b-realistic-terrain`
- **Base:** `main` @ `d23cdab` (commit inicial, só com `README.md`)
- **Versão do mod:** `v0.1.0` (`horizon-mod.toml` e `Cargo.toml` em sincronia)
- **Skill aplicada:** `Realistic_Terrain.SKILL` (Drive), arquivo `SKILL.md`
  (`horizon-native-rust-mod`), Minecraft Java Edition **26.3**, `api = "0.2"`,
  Horizon pinado em `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`

---

## 1. O que foi feito

### 1.1 Base da skill aplicada na raiz

Todo o conteúdo de `Realistic_Terrain/` da skill foi copiado para a raiz do
repositório:

| Caminho | Conteúdo |
| --- | --- |
| `horizon-mod.toml` | Manifesto nativo: `id = "realistic_terrain"`, `[native]` com `game = "26.3"`, `horizon` e `mixins` pinados em 40 hex |
| `Cargo.toml` | Crate Rust 2024 + `[lints.rust]` + `[lints.clippy]` + `[profile.release]` (`lto`, `codegen-units = 1`, `opt-level = 3`) |
| `src/` | 9 módulos: `lib`, `constants`, `noise`, `spline`, `hydrology`, `biome_map`, `generator`, `settings`, `tests` |
| `data/realistic_terrain/worldgen/density_function/tectonic_continents.json` | Nó JSON que usa a `DensityFunction` nativa |
| `assets/realistic_terrain/lang/` | `en_us.json`, `pt_br.json`, `pt_pt.json` (paridade de 12 chaves) |
| `docs/` | Portal de download bilíngue (PT-BR/EN), `build-info.json`, `.nojekyll` |
| `examples/README.md` | Exemplos de preview offline e teste in-game |
| `tools/` | `verify_assets.py`, `preview_terrain.py`, `build_pages.py` (+ `sdk_stub.py` novo) |
| `.github/workflows/` | `ci.yml`, `release.yml`, `pages.yml` |
| `icon.png`, `LICENSE`, `CHANGELOG.md`, `README.md`, `.gitignore` | Metadados do pacote |

**Invariantes do `SKILL.md` respeitadas e verificadas por `tools/verify_assets.py`:**

1. Pino de build só em `horizon-mod.toml` (`[native]`), nunca em
   `[package.metadata.horizon]` do `Cargo.toml`.
2. Nenhum `.rs` ou `.toml` avulso fora de `src/` (o empacotador do Horizon
   recusa com `unexpected package path`). Lints e `[profile.release]` dentro do
   `Cargo.toml`; testes em `src/tests.rs`; ferramentas em Python.
3. Sem `build.rs` e sem `[features]`.
4. `#![deny(unsafe_code)]` (nunca `forbid`), que impediria o wrapper FFI da engine.
5. Arquivos `0644` (sem `+x`); scripts rodados como `python3 tools/...`.
6. Worldgen nativo `Send + Sync`, sem `Host` nos *workers* de chunk.

### 1.2 Correções feitas sobre a base da skill

A base da skill **não passava** em dois portões que ela mesma define. Corrigido:

1. **`cargo fmt --check` falhava** em 6 dos 9 módulos (`biome_map.rs`,
   `hydrology.rs`, `lib.rs`, `noise.rs`, `spline.rs`, `tests.rs`). Todo o `src/`
   foi reformatado com `rustfmt` 1.10 (estável, `edition 2024`, `max_width = 100`)
   e agora passa `--check` sem diferenças.
2. **`cargo clippy -- -D warnings` falhava** com 11 avisos (`approx_constant` ×8
   em `noise.rs`, `needless_update` em `lib.rs`, `needless_range_loop` ×2 em
   `generator.rs`). Todos resolvidos sem mudar a matemática:
   - constantes de gradiente passaram a usar `std::f64::consts::FRAC_1_SQRT_2`;
   - `..Default::default()` removido de `DimensionSettings` (o struct da API tem
     exatamente esses campos);
   - laços do grid 5×5 trocados por `iter_mut().enumerate()`.
3. **`[workspace]` vazio removido do `Cargo.toml`.** Um native mod é **um crate**
   dentro do workspace compartilhado do launcher; declarar `[workspace]` é
   recusado pelo builder (documentado em
   `docs/modding/src/reference/sdk/03-in-a-project.md`, “Mod crates cannot
   declare `[patch]`, `[replace]` or `[workspace]`”). O template original tinha
   um `[workspace]` solto no fim do arquivo.

### 1.3 O terreno não chegava às montanhas (corrigido e verificado)

Bug real encontrado ao medir a distribuição de alturas do **próprio motor**
(amostragem 96×96 em 6 km × 6 km, seed `2026`):

| Antes | Depois |
| --- | --- |
| `min Y = 40`, `max Y = 129`, mediana `73` | `min Y = 19`, `max Y = 206`, mediana `73` |
| `0,00 %` do terreno em `Y ≥ 142` | `~1,5 %` em `Y ≥ 142`, `~0,11 %` em `Y ≥ 178` |
| "cordilheiras alpinas" no README, mas nenhuma | picos alpinos de verdade, com neve |

Causa: o `fBm` soma oitavas de ruído limitado, então sua faixa real é
`≈ [-0,55, 0,55]` e não `[-1, 1]`. Sem compensação, continentes, erosão e
relevo ficavam no meio de todas as splines, e o `ridged multifractal` (média
`0,65`) só usava o terço de baixo do orçamento de relevo. O `land_factor`
(`0.08..=1.0`) achatava o relevo já na costa.

Correção em `src/generator.rs` (só forma, sem mexer nas splines nem nos testes
de invariante):

```rust
const CONTINENT_GAIN: f64 = 2.1;   // recupera a faixa útil da spline continental
const EROSION_GAIN: f64 = 2.1;     // idem para a spline de erosão
ridge.powf(1.45)                   // puxa as cristas para cima, sem sair de [0, 1]
((continent + 0.16) / 0.28).clamp(0.15, 1.0)  // encostas mantêm o relevo
```

Três testes novos em `src/tests.rs` travam isso (14 no total):
`continental_gain_recovers_the_full_spline_range` (máx ≥ 170, mediana na faixa
costeira, 0,5 %–8 % alpino, picos raros), `rivers_at_sea_level_or_below_only_exist_inland`
e `terrain_params_change_the_shape`.

**`tools/preview_terrain.py` reescrito como porta fiel do motor.** O render
antigo era uma aproximação (spline diferente, rios diferentes) e escondia o
problema. Agora é linha a linha o mesmo caminho de `sample_column_with_params`
+ `sample_river`/`apply_river_carving`, com os mesmos sais e constantes —
conferido amostra a amostra contra o Rust (8 pontos, diferença zero após
arredondamento). O preço é tempo: ~20 s para `256×256` em Python puro (antes o
README prometia "< 1 s", que era falso). O README, o `examples/README.md` e o
CI foram atualizados, e o CI passou a usar `--size 48 --step 24`.

Mapa publicado em `docs/assets/preview_seed_2026.png` (seed `2026`, `384×384`,
`16` blocos/pixel, região de 6144 × 6144 blocos) e mostrado no portal com as
estatísticas medidas (`65 % terra · 35 % oceano · 1,5 % acima de Y142 · …`).

### 1.4 Ferramentas endurecidas

`tools/verify_assets.py` (continua zero-dependência, `python3` puro) agora
também falha em:

- uma pasta nova na raiz que não esteja na lista publicável
  (`Unexpected repository root entries`);
- divergência entre a árvore do `README.md` e as pastas do repositório
  (renomear `examples/` sem atualizar o README, por exemplo);
- arquivo de código com permissão diferente de `0644`;
- `[workspace]` no `Cargo.toml`;
- `pages.yml` que volte a tentar compilar código nativo (o `.hmod` é artefato de
  Release, não de Pages).

`tools/sdk_stub.py` (**novo**): escreve um workspace Cargo descartável em
`target/sdk-stub/` com um *stub* de `mod_api` que espelha as assinaturas usadas
pelo mod (inspiradas em `crates/sunrise-mod-vocab` do SDK upstream) mais uma
cópia de `src/`. Assim `cargo clippy` e `cargo test --lib` rodam **sem** o SDK
pinado e **sem rede**. Nada é versionado (o workspace vive em `target/`).

`tools/build_pages.py`: o modo `--sync-docs` agora é reprodutível (não grava
`git_sha` nem timestamp), para não sujar a árvore a cada execução.

`docs/`: o botão de download não aponta mais para um arquivo inexistente quando
não há Release — cai para a página de Releases e mostra uma nota explicando que
o `.hmod` sai assim que o build do SDK pinado estiver disponível.

### 1.5 Workflows

| Workflow | O que roda | Bloqueia o PR? |
| --- | --- | --- |
| `ci.yml` / `fast-checks` | `verify_assets.py`, `preview_terrain.py`, `build_pages.py`, `cargo fmt --check` (matriz Ubuntu / Windows / **macOS em `macos-15-intel`**, ver nota abaixo) | Sim |
| `ci.yml` / `engine-tests` | stub do SDK + `RUSTFLAGS=-D warnings cargo clippy` + `cargo test --lib` (20 testes) | Sim |
| `ci.yml` / `api-parity` | `tools/sdk_parity.py` compara o stub com a árvore pinada (15 formas de API); pula com aviso enquanto o pin não for alcançável | Sim, quando o pin existir |
| `ci.yml` / `sdk-pack` | `cargo install cargo-horizon-mod --rev <pin>` + `cargo horizon-mod build` + `check` | Só quando o build pinado existir (ver §3) |
| `ci.yml` / `security-audit` | licenças/manifestos + varredura de artefatos e credenciais | Sim |
| `release.yml` | tag `v*` → valida versão → empacota → publica `.hmod` + `.sha256` | — |
| `pages.yml` | monta e confere `_site/` a partir de `docs/` e publica no GitHub Pages; se o Pages ainda não estiver habilitado no repositório, registra o aviso com o passo a passo em vez de falhar | — |

### 1.6 Configurações reais da API (substitui o `SettingRegistry` inventado)

A versão anterior de `src/settings.rs` usava uma API que **não existe** no build
pinado (`SliderSetting`, `ToggleSetting`, `SettingRegistry::add_slider/add_toggle`,
`Hooks::settings`/`on_setting_changed`). O módulo foi reescrito contra o que está
de fato em `f1bb66f`:

- `Hooks::register(&self, &mut dyn Registrar, &RegistrationContext)` declara as
  opções com `SettingSpec::range(key, label, min, max, step, default)` e
  `SettingSpec::toggle(key, label, default)`, ambos com `.tooltip(...)`, via
  `Registrar::register_setting` — o `Registrar` do `mod_api` é a união dos
  registradores de área (`parts/unions.rs.in` é preenchido com um supertrait por
  família), então a mesma referência declara o mundo **e** as opções.
- Os valores guardados voltam a ser lidos no início do registro com
  `RegistrationContext::setting(mod_id, key) -> Result<Option<String>, _>` —
  o único ponto em que o mod enxerga a escolha do jogador antes do primeiro
  chunk. Chaves e rótulos seguem `config.realistic_terrain.<key>`.
- O terreno continua sendo lido de `AtomicU32`/`AtomicBool` nas threads de
  worldgen, sem host: `apply_range` é o **único** clamp, e `None` nunca reseta
  um valor. Um `SettingSpec` recusado pela API é pulado, com o padrão afinado no
  lugar (nada de pânico em jogo).
- `player_logged_in` usa `ServerHost::player_tell(PlayerRef, Text::literal(..))`,
  como em `host/players.rs:652` + `text/mod.rs:220`.
- `setting_changed(&self, &mut dyn ClientHost, &mut SettingChangedEvent<'_>)` está
  ligado: é `side = "client"`, `contract = "listen"`, `owner = "mod_id"` em
  `hooks/setting_changed.rs`, o valor já foi guardado antes do hook, e as leituras
  tipadas `setting_f64`/`setting_bool` (`host/config.rs:209/219`) alimentam os
  átomos por `apply_live`. Resultado: mexer num slider vale **no próximo chunk**,
  sem reiniciar. A assinatura não é um chute: o próprio gerador de dispatch
  escreve a fixture `fn setting_changed(&self, _: &mut dyn generated::ClientHost,
  _: &mut generated::SettingChangedEvent<'_>)` (`dispatch.rs:2069`) e o tipo de
  evento é `{HookId}Event` com campos `mod_id`/`key` (`dispatch.rs:354, 2074`).

**Não ligado ainda:** o arquivo de configuração de servidor dedicado
(`Config { mod_id, kind: ConfigKind, file, default }` + `Hooks::register_configs`
e `config_loading`/`config_reloading`). As formas foram lidas em
`crates/horizon-mod-vocab/src/game.rs` e nos `native_hooks/mod_configs.rs`, mas o
tipo de argumento do listener não aparece em nenhum gerador visível; arriscar a
assinatura quebraria o build inteiro do mod. Enquanto isso, as opções de terreno
são do cliente (`Options > Mods > Realistic Terrain`), e o servidor usa os
padrões afinados. O passo a passo está em `docs/KNOWN-ISSUES.md` §2b.

**Correção de dimensão:** `DimensionSettings::sea_level` estava implícito. Um
nível cujo gerador é de mod **não tem** nível do mar legível nas *noise settings*
(`world/dimension.rs`), então `frontier` agora declara `sea_level: Some(SEA_LEVEL)`
e `noise_settings: "minecraft:overworld"` (de onde os estágios vanilla tiram
superfície, aquífero dos *carvers* e base de estruturas). Sem isso, spawn de
mobs, chuva/neve, mapas e phantoms usariam 63 “por acidente”, não por contrato.

**Custo por chunk do nó de densidade:** `DensityFunction::fill` agora é
sobrescrito. O valor de `realistic_terrain:tectonic_relief` não depende de y
(`varies_with_y` = `false`), mas o *default* da trait chama `sample` em **cada
slot** do volume, e cada `sample` custa uma coluna inteira (fBm continental,
multifractal com cristas, *domain warp*, rede de rios). Com o grafo de densidade
lido por chunk — e de novo por *far terrain*, alturas de estrutura, clima e
aquíferos, nas threads de worldgen — uma coluna é calculada e repetida por todo
o eixo y do buffer (layout da API: y mais rápido, depois x, depois z), gravando
todos os slots. Um teste novo compara `fill` com `sample` slot a slot e confere
finitude e o `range()` declarado.

**Guarda-corpo novo:** `tools/sdk_parity.py` compara o stub com a árvore pinada
(arquivo + declaração) e o job `api-parity` roda isso no CI assim que o pin for
alcançável — a divergência aparece ali, não dentro do `cargo horizon-mod build`.

---

### 1.7 Runner macOS: `macos-15-intel` em vez de `macos-latest`

A partir de 2026-11-26 a infraestrutura do GitHub passou a falhar jobs de macOS **arm64**
(`macos-latest`) por falta de capacidade: o job fica na fila e é cancelado após ~15 min com
*"The job was not acquired by Runner of type hosted even after multiple attempts"* e **zero
steps** — a run inteira fica vermelha e o *badge* também, sem nada de errado no código. Foi o
que aconteceu com `main` em `69deb94` e `f521345` (este último já com o PR #5 mesclado).

`macos-15-intel` é um pool *hosted* separado (imagem Intel, documentada pelo GitHub) que
continua recebendo runner. Duas mudanças em `ci.yml`:

1. o runner do macOS virou `macos-15-intel`;
2. o **nome do check** passou a vir de uma chave `platform` da matriz
   (`Verify & Format (macos)`), não do rótulo do runner — assim o mesmo pode ser trocado de novo
   (por exemplo quando o GitHub aposentar as imagens Intel, previsto para agosto de 2027) sem
   renomear o check e sem quebrar regra de check obrigatório.

`timeout-minutes` do job foi de 15 para 25: ele **não** cobre tempo de fila, só execução.

### 1.8 Build local do `.hmod` sem o release do SDK

`tools/build_hmod.py` (novo) + `docs/BUILD-HMOD.md` (novo, em PT-BR para Windows).

A cadeia, verificada no código da árvore pública (`rdbtCVS/horizon`, acessível de novo):

1. `sdk_fetch::game_tree()` devolve a árvore do jogo quando a dependência
   `horizon-mod-api` é **path** para `crates/horizon-mod-api` *e* o projeto está
   dentro do workspace dela — nesse caso o `cargo horizon-mod` **não baixa SDK**.
2. O `Layouts::build` roda `cargo metadata` com a toolchain **pinada** da árvore
   (`tools/ci/rust-version` = `1.99.1`), via `rustup run`.
3. `Index::read` só confere formato, `build.commit` e a coerência dos nomes de
   asset — `sdk.json` **não** carrega hash do conteúdo. Como o caminho (1) evita
   todo o `fetch`, nada precisa ser forjado; e não foi.
4. O `Cargo.toml` do mod **não** pode ser reescrito em definitivo:
   `check_sdk_dependency` exige a forma `.horizon/sdk/api/crates` e o
   `verify_assets.py` também. Por isso a reescrita acontece só na **cópia
   descartável**, dentro da árvore.

Validado aqui com um *test double* de `rustup` e de `cargo-horizon-mod` (o sandbox
não alcança `crates.io` nem `sh.rustup.rs`): os 6 passos rodam, a reescrita é
feita, a saída do build é lida, o `.hmod` é copiado para
`target/horizon-mod/` e os dois diagnósticos (exact-build-only e *missing
required inputs*) aparecem. Falhas encontradas e corrigidas nesse processo:
o projeto tem de ficar **dentro** da árvore (`starts_with`), rodar o script de
novo precisa limpar a cópia anterior, e o `cargo install` do tool tem de vir
**antes** de registrar o membro temporário no workspace.

**Não validado:** o build de verdade (rede) e o carregamento em jogo. Se o
empacotador exigir a *wasm standard library* (`-Zbuild-std`, nightly), o `.hmod`
não sai por nenhum caminho até o release voltar — e o script diz isso.

---

## 2. Validação executada localmente (30/11/2026)

| Verificação | Resultado |
| --- | --- |
| `python3 tools/verify_assets.py` | **OK** — `realistic_terrain v0.1.0 [native game=26.3 horizon=f1bb66f]`, 9 módulos Rust, 4 JSONs, 12 chaves de idioma, ícone 256×256 |
| `python3 tools/build_pages.py --sync-docs` | **OK** — portal reconstruído em `docs/` |
| `python3 tools/build_pages.py --out _site` | **OK** — bundle completo (`.nojekyll`, `index.html`, `app.js`, `styles.css`, `assets/icon.png`, `build-info.json`) |
| `python3 tools/preview_terrain.py --seed 2026 --size 384 --step 16 --stats` | **OK** — PNG 384×384 + estatísticas, ~21 s |
| `rustfmt --check --edition 2024 src/*.rs` | **OK** — 9/9 sem diferenças |
| `cargo clippy` (stub, `RUSTFLAGS=-D warnings`, `--all-targets`) | **OK** — 0 avisos |
| `cargo test --lib` (stub) | **OK** — 22/22 testes passando |
| `python3 tools/sdk_parity.py --pin <checkout f1bb66f> --strict` | **OK** — 15/15 formas de API conferidas |
| `node --check docs/app.js` | **OK** |
| Comparação Python × Rust do motor | **OK** — 8 amostras, mesma altura (`70,64,28,59,48,98,67,60`) |
| `node --check docs/app.js` / `app.js` no portal | **OK** — portal servido localmente, todos os assets 200 |
| CI no GitHub (`CI` #1, #2) | **OK** — 6 jobs verdes nas duas rodadas (Ubuntu/Windows/macOS, engine, sdk-pack, auditoria) |
| `Deploy GitHub Pages` | **bloqueado** — token não pode criar o site; ver §3 e `docs/KNOWN-ISSUES.md` |

Ferramentas desta validação (todas fora do repositório, nada versionado):
Rust 1.99.0 + rustfmt 1.10 + clippy (pacotes npm de toolchain), Node 24.

---

## 3. Pendências e riscos conhecidos

Detalhes e o passo a passo para resolver estão em **`docs/KNOWN-ISSUES.md`**.
Resumo:

1. **O build pinado do SDK não está acessível.** `https://github.com/horizon-rust/horizon`
   responde 404 (visível apenas para quem tem acesso; a skill pina
   `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`). Sem ele, `cargo horizon-mod build`
   e o `cargo install --git ... --rev <pin>` não funcionam — nem aqui nem no
   GitHub Actions. Consequência: **não há `.hmod` compilado** e o Release
   `v0.1.0` sai **sem binário** até alguém com acesso publicar o SDK/build.
   O CI detecta isso, avisa no *summary* e **não** falha por causa de um
   repositório de terceiros.
2. **A superfície da API foi conferida no próprio *pin*.** O código compila e
   passa no Clippy contra `tools/sdk_stub.py`, um *stub* cujas formas foram
   lidas arquivo por arquivo na árvore pinada
   (`f1bb66f353cf67f2aa4665293fc75c8d91186fc7`): `Hooks::register(&self, &mut
   dyn Registrar, &RegistrationContext)`, `ChunkGenerator`, `BiomeSource`,
   `DensityFunctionType`, `declare_biome_region`, `DimensionSettings`
   (não-exaustivo, `..Default::default()`), `Settings` reais
   (`SettingSpec::range/toggle` + `Registrar::register_setting`,
   `RegistrationContext::setting` para o valor guardado) e
   `ServerHost::player_tell(PlayerRef, Text)`. O quadro item a item está em
   `docs/KNOWN-ISSUES.md` §2.
   **Ainda em aberto:** o arquivo de configuração para servidor dedicado
   (`register_configs`/`config_loading`) não está ligado, porque o tipo exato do
   evento não aparece nos geradores visíveis; as opções de terreno hoje são do
   cliente (`Options > Mods > Realistic Terrain`).
3. **Publicação do GitHub Pages precisa ser habilitada no repositório**
   (Settings → Pages → Source: *GitHub Actions*). O token do workflow **não**
   tem permissão para criar o site (`403 Resource not accessible by
   integration` no `POST /repos/.../pages`), então `actions/configure-pages`
   com `enablement: true` não resolve. O `pages.yml` agora monta e confere o
   bundle mesmo assim e escreve o passo a passo no *summary* (sem deixar a run
   vermelha). É um clique humano de uma vez; o `.hmod` não depende disso.
4. **Sem validação in-game.** Não há como rodar o Horizon Launcher neste
   ambiente: o terreno foi verificado por matemática (11 testes de invariantes,
   determinismo, cotas Y, continuidade C¹, rios) e por render offline, não por
   “abrir um mundo”.

---

## 4. Próximos passos sugeridos

1. Quando o SDK pinado estiver público (ou o pin for trocado por um build
   público), rodar `cargo horizon-mod build` — o job `sdk-pack` do CI passa a
   valer como portão de verdade e o Release `v0.1.0` ganha o `.hmod`.
2. Conferir na API real os três itens do §3.2 (`DensityFunctionType`,
   `register_density_function_type`, `declare_biome_region`) e ajustar
   `src/generator.rs` / `src/lib.rs` se necessário.
3. Habilitar Pages e criar o ambiente `github-pages`.
4. Testar in-game: dimensão `realistic_terrain:frontier` e a região
   `realistic_terrain:cordillera` no Overworld.
5. Ajuste fino opcional do relevo (as constantes de forma agora são nomeadas e
   documentadas em `src/generator.rs`): `CONTINENT_GAIN`/`EROSION_GAIN` controlam
   quanto do relevo aparece e `ridge.powf(1.45)` a agudeza das cristas. Mexer
   nisso exige re-renderizar o mapa e atualizar as estatísticas do portal.
6. Ideias de evolução (não iniciadas): biomas próprios (em vez de só vanilla),
   cavernas/aquíferos próprios, `create_biomes` no gerador para alinhar as
   células de bioma ao terreno, presets de configuração e página com mapas de
   exemplo por seed.
