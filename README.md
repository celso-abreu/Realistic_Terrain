# Realistic Terrain

**v0.1.0 — Native multi-threaded procedural terrain generator for [Horizon](https://github.com/horizon-rust/horizon) (`Minecraft: Java Edition 26.3`, pinned build `f1bb66f`).**

Inspired by Java Edition realistic worldgen mods (*Tectonic*, *Terralith*, *TerraForged*), **Realistic Terrain** uses Horizon's **Native Route (`[native]`)** so terrain synthesis runs directly as compiled machine code across all CPU worker threads (`Send + Sync`, zero Wasm boundary overhead).

> **Build status.** The source in `src/` is complete, formatted, lint-clean and
> unit-tested (`cargo test --lib`, 22 tests). Packing the `.hmod` needs the
> Horizon build pinned in `[native]` (`f1bb66f`), which is **not publicly
> fetchable right now**; until it is, `CI` skips (and reports) the pack step and
> `Release` refuses to publish an artifact-less release. Everything else — the
> engine, the checks and this portal — works. See
> [`docs/KNOWN-ISSUES.md`](docs/KNOWN-ISSUES.md) for the exact steps once the
> pin resolves, and [`docs/WORKLOG.md`](docs/WORKLOG.md) for the change log.

---

## What It Registers

1. **Overworld Biome Region (`realistic_terrain:cordillera`):**
   - Automatically blends realistic continental coastlines, alpine cordilleras, windswept foothills, and meandering river basins into standard Overworld worlds (`weight = 6` alongside vanilla's `10`).
2. **Custom Density Function Node (`realistic_terrain:tectonic_relief`):**
   - Callable from any `data/*/worldgen/density_function/*.json` file (see `data/realistic_terrain/worldgen/density_function/tectonic_continents.json`) to inject domain-warped tectonic plates and ridged mountain chains into vanilla's noise router.
3. **Full Native Chunk Generator & Biome Source (`realistic_terrain:frontier` + `realistic_terrain:continental_biomes`):**
   - Powers the custom **`realistic_terrain:frontier`** dimension (`Y = -64..320`) using C¹ monotone cubic Hermite splines, domain-warped fBm continents, ridged multifractal peaks, carved riverbeds below `Y = 63`, and full `VanillaStages` (`surface`, `carvers`, `structures`, `features`).
4. **In-Game Mod Settings (`Options > Mods > Realistic Terrain`):**
   - Configure **Continental Scale**, **Mountain Relief**, **Ridge Sharpness**, **River Width**, **Valley Carving**, and the **join summary** chat line, through the SDK's real `SettingSpec` range/toggle API. A moved slider takes effect on the next chunk (no restart); values are per client and persist across sessions; a dedicated server keeps the tuned defaults (the server-side config file is item 2b in `docs/KNOWN-ISSUES.md`).

---

## Install & Play (Horizon Launcher)

### From GitHub (Players)
```sh
horizon-launcher mods add-github https://github.com/celso-abreu/Realistic_Terrain --trust-native-code
horizon-launcher native-build --instance "My Instance"
```
Or open **Mods > Add from GitHub** in the Horizon Launcher and paste `https://github.com/celso-abreu/Realistic_Terrain`.

### Local Developer Workflow
```sh
# 1. Install cargo-horizon-mod matching the pinned Horizon commit
cargo install --locked --git https://github.com/horizon-rust/horizon --rev f1bb66f353cf67f2aa4665293fc75c8d91186fc7 cargo-horizon-mod

# 2. Verify manifests, native layout invariants, JSONs, lang parity & icon.png
python3 tools/verify_assets.py

# 2b. Lint and test the engine without the SDK: writes a stub mod-API workspace
python3 tools/sdk_stub.py
cargo clippy --manifest-path target/sdk-stub/Cargo.toml --workspace --all-targets
cargo test --manifest-path target/sdk-stub/Cargo.toml --lib

# 2c. With a checkout of the pinned build at hand, diff that stub against it
#     (11 API shapes; the `api-parity` CI job runs this whenever the pin is reachable)
python3 tools/sdk_parity.py --pin /path/to/horizon-checkout --strict

# 3. Fetch .horizon/sdk/, scan API uses.json & pack target/horizon-mod/realistic_terrain.hmod
cargo horizon-mod build
cargo horizon-mod check target/horizon-mod/realistic_terrain.hmod

# 4. Run formatting, Clippy & pure-Rust unit tests
cargo fmt --check
cargo clippy -- -D warnings
cargo test --lib

# 5. Render a seed-exact hypsometric terrain preview PNG (256x256 takes ~20 s)
python3 tools/preview_terrain.py --seed 2026 --size 256 --step 12 --out target/terrain_preview.png --stats

# 6. Build into a local Horizon Launcher instance
horizon-launcher native-build . --instance "My Instance" --trust-native-code
```

---

## Repository Layout

```text
horizon-mod.toml            # Native manifest: id = "realistic_terrain", [native] Horizon & mixins pins
Cargo.toml                  # Rust 2024 crate + [lints] + [profile.release] (lto=true, codegen-units=1)
icon.png                    # 256x256 alpine & river emblem (8-bit RGBA, binary corner alpha)
LICENSE                     # Dual SPDX license (MIT OR Apache-2.0)
CHANGELOG.md                # Semantic Versioning history
src/
  lib.rs                    # #[mod_api::horizon_mod] entry point & worldgen registrations
  constants.rs              # IDs, elevation bounds (-64..320), sea level & default tuning constants
  noise.rs                  # Deterministic SplitMix64 hash, 2D/3D gradient noise, Domain Warp & Ridged fBm
  spline.rs                 # Monotone C1 Cubic Hermite splines (continental, erosion & peak curves)
  hydrology.rs              # Continuous meandering river channels, bank blending & fjord transitions
  biome_map.rs              # 14-biome climate & elevation classifier for 4x4x4 quart cells
  generator.rs              # Stateless Send+Sync ChunkGenerator, BiomeSource & DensityFunctionType
  settings.rs               # `Options > Mods` settings (`SettingSpec`) kept in atomics for worker threads
  tests.rs                  # Deterministic math, spline C1 continuity, hydrology & chunk invariants
data/realistic_terrain/
  worldgen/density_function/tectonic_continents.json
assets/realistic_terrain/
  lang/                     # en_us.json, pt_br.json, pt_pt.json
examples/                   # Offline heightmap rendering & in-game dimension testing examples
tools/
  verify_assets.py          # Enforces Horizon Native package rules, JSON syntax, PNG alpha & lang parity
  preview_terrain.py        # Seed-exact port of the engine's sampling; shaded hypsometric PNG + --stats
  build_pages.py            # Static GitHub Pages portal builder (`docs/` -> `_site/`)
  sdk_stub.py               # Writes a stub mod-API workspace so `cargo test`/`clippy` run without the SDK
  sdk_parity.py             # Diffs that stub against a checkout of the pinned SDK (15 shapes)
  build_hmod.py             # Packs `realistic_terrain.hmod` with no SDK release (docs/BUILD-HMOD.md)
docs/                       # Bilingual (PT-BR / EN) download portal + maintainer notes
  assets/preview_seed_2026.png # Seed 2026 terrain map, rendered by preview_terrain.py
  KNOWN-ISSUES.md           # What still blocks a shippable `.hmod`, and the fix for each item
  WORKLOG.md                # Change log of the repository structuring, in Portuguese
.github/workflows/          # CI matrix, tagged Release (`v0.1.0`) & GitHub Pages deploy
```

The layout above is checked by `python3 tools/verify_assets.py`: a folder added
here without a line in this tree (or the reverse) fails CI.
