# Changelog

All notable changes to **Realistic Terrain** follow [Semantic Versioning 2.0.0](https://semver.org/).

---

## `Unreleased`

### Fixes
- **Settings now use the API the pinned build actually has.** The previous
  `README`/`src/settings.rs` pair described `SliderSetting`, `ToggleSetting`,
  `SettingRegistry::add_slider/add_toggle` and `Hooks::settings` /
  `on_setting_changed`; none of those exist in `f1bb66f`. The module declares the
  five range sliders and the summary toggle with
  `SettingSpec::range/toggle(…).tooltip(…)` through
  `Registrar::register_setting` (the `Registrar` union trait a hook receives), and
  reads the values the player kept from the previous session with
  `RegistrationContext::setting(mod_id, key)` at the start of `register`, before
  the first chunk. The worker-thread reads stay lock-free (`AtomicU32` /
  `AtomicBool`) and `apply_range` is the one clamp.
- **`player_logged_in` reports through the real chat API** —
  `ServerHost::player_tell(PlayerRef, Text::literal(..))` — instead of a `Player`
  shim.
- **`tools/sdk_parity.py` (new) + `api-parity` CI job:** the stub is now diffed
  against the pinned tree (10 API shapes, file + declaration) whenever the pin is
  reachable, so a shape the stub gets wrong fails a named job instead of the whole
  `.hmod` build.

### Features
- **Settings apply live.** `setting_changed` is subscribed (client side, routed by
  `owner = "mod_id"`) and copies the opened value into the atomics the worldgen
  threads sample, so moving a slider takes effect on the next chunk instead of
  after a restart. The handler's signature is the one the pin's own dispatch
  generator emits (`dispatch.rs:2069`).

- **`frontier` gets the right sea level.** `DimensionSettings.sea_level` is now
  `Some(SEA_LEVEL)` (63) — a level whose chunk generator is a mod's own cannot be
  read a sea level from the noise settings, and mob spawning, rain, snow, maps and
  phantoms use this value — and `noise_settings` names `minecraft:overworld`, which
  is where the surface/carvers/structures vanilla stages take their settings from.

### Performance
- **`realistic_terrain:tectonic_relief` fills a volume in one column per column.** The node
  only depends on x and z (`varies_with_y` is false), but the trait's default `fill` calls
  `sample` for every slot — and each sample is a full column synthesis (continental fBm, ridged
  multifractal, domain warp, river network). A density graph is read per chunk, and again by far
  terrain, structure heights, climate and aquifers, on the worldgen workers. `fill` is now
  overridden: one value per column, repeated down every y of the API's buffer (y fastest, then
  x, then z), every slot written. A new test checks `fill` against `sample` slot by slot, plus
  finiteness and that every value stays inside the range the node reports.

### CI
- **The macOS leg of `fast-checks` runs on `macos-15-intel`.** `macos-latest` resolves to
  GitHub's Apple-silicon pool, which since 2026-11-26 frequently never hands the job a runner
  ("The job was not acquired by Runner of type hosted", cancelled after ~15 minutes with zero
  steps, run red, badge red). `macos-15-intel` is GitHub's documented separate hosted Intel pool
  and keeps acquiring runners. `timeout-minutes` does not cover queue time, so a different pool
  is the lever. The check is now named from a `platform` matrix key (`Verify & Format (macos)`)
  instead of the runner label, so the runner can change again without renaming the check — and
  the job timeout went 15 → 25 minutes for real hangs.

### Build
- **`tools/build_hmod.py`: packs `realistic_terrain.hmod` with no SDK release.** The official
  `cargo horizon-mod build` fetches the SDK from `horizon-rust/horizon` releases, which 404 (issue
  §1). The tool has a supported alternative — `sdk_fetch::game_tree` builds against a checkout
  when `horizon-mod-api` is a path to its `crates/horizon-mod-api` inside the same workspace — so
  the script clones the public mirror, copies this repository into a throwaway folder there, and
  builds there. No `sdk.json`, checksum or signature is written or forged, and the repository is
  untouched (`target/` only). It reports honestly when the package can only come out
  exact-build-only, and when the packager needs the wasm standard library that only the release
  builds. `docs/BUILD-HMOD.md` is the Windows walkthrough.
- **Note on the format:** `.hnmod` is retired — launcher 0.2.70 unified everything into `.hmod`.
  Anything this repository produces is `.hmod`.

### Notes
- The dedicated-server config file (`Hooks::register_configs` /
  `config_loading`) is deliberately **not** wired yet: the listener's argument
  type does not appear in the pinned tree's generated sources, and a wrong guess
  breaks the mod build. Settings are client-side until then
  (`Options > Mods > Realistic Terrain`); see `docs/KNOWN-ISSUES.md` §2b.
- `cargo test --lib` is 22 tests (7 of them cover the settings path: ranges,
  defaults, clamping, missing values, kept-value parsing, undeclared keys and
  parameter mapping).


## `v0.1.0` — Initial Native Worldgen Engine (2026-11-22)

### Features
- **Native Multi-Threaded `ChunkGenerator` (`realistic_terrain:frontier`):** stateless `Send + Sync` worker-thread terrain synthesis combining domain-warped continental fBm, ridged multifractal alpine cordilleras, monotone cubic Hermite (`C¹`) elevation splines, and continuous meandering river networks with full `VanillaStages` decoration (`surface`, `carvers`, `structures`, `features`).
- **Native `BiomeSource` (`realistic_terrain:continental_biomes`):** zero-allocation 4×4×4 quart-cell climate & hypsometric classifier mapping temperature, humidity, continentalness, erosion, and river proximity across 14 Overworld biomes.
- **Native `DensityFunctionType` (`realistic_terrain:tectonic_relief`):** custom JSON-decodable density node usable directly inside `data/*/worldgen/density_function/*.json` graphs.
- **Overworld `BiomeRegion` (`realistic_terrain:cordillera`):** weighted Overworld region (`weight = 6`) seamlessly blending alpine peaks, forested slopes, coastal fjords, and river plains into standard Overworld saves.
- **Mod Config (`src/settings.rs`) & Offline Relief Renderer (`tools/preview_terrain.py`):** 6 live terrain tuning parameters in **Options > Mods > Realistic Terrain > Config** plus a zero-dependency PNG heightmap previewer.

### Fixes
- **Relief now reaches the alpine band.** fBm's own range is about `[-0.55, 0.55]`, so continents, erosion and relief sat in the middle of every spline: the engine topped out at `Y = 129` and never generated a mountain above `Y = 142` (measured on a 96×96 sample of a 6 km × 6 km region, seed 2026). Continental and erosion sampling now recover the full spline range (`CONTINENT_GAIN`/`EROSION_GAIN`), ridge crests are stretched with `powf(1.45)`, and the inland relief ramp starts at `0.15`. Same region now spans `Y = 19..206` with ~1.5% of the terrain above `Y = 142`.
- **`tools/preview_terrain.py` is a faithful port of the engine** (`sample_column_with_params`, both spline curves and `sample_river`), verified against the Rust code sample for sample, and gained `--stats`. The previous renderer used different curves and hid the relief bug; it is correspondingly slower (~20 s for 256×256 in pure Python).
- **`src/` is rustfmt- and clippy-clean** at the mod's own lint level (`-D warnings`), and the stray empty `[workspace]` table is gone from `Cargo.toml` (a native mod is one crate in the launcher's workspace).
