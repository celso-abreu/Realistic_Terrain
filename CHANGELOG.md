# Changelog

All notable changes to **Realistic Terrain** follow [Semantic Versioning 2.0.0](https://semver.org/).

---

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
