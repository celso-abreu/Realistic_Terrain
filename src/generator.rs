//! Native Horizon worldgen implementations (`ChunkGenerator`, `BiomeSource`, `DensityFunctionType`).

use crate::biome_map::{PALETTE_BIOMES, classify_biome_index, sample_climate};
use crate::constants::{
    DEEPSLATE_TOP_Y, SALT_CONTINENT, SALT_DETAIL, SALT_EROSION, SALT_RIDGES, SALT_WARP_X,
    SALT_WARP_Z, SEA_LEVEL, WORLD_HEIGHT, WORLD_MIN_Y,
};
use crate::hydrology::{apply_river_carving, sample_river};
use crate::noise::{domain_warp_2d, fbm_2d, hash2d, ridged_multifractal_2d};
use crate::settings::{TerrainParams, current_params};
use crate::spline::{continental_base_elevation, erosion_relief_amplitude};
use mod_api::{
    BiomeSource, BlockKey, ChunkAccess, ChunkGenerator, DensityFunction, DensityFunctionType,
    VanillaStages, serde_json,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct ColumnSample {
    pub surface_y: i32,
    pub continentalness: f64,
    pub erosion: f64,
    pub ridge: f64,
    pub river_channel: f64,
}

pub fn sample_column_with_params(seed: i64, x: i32, z: i32, params: TerrainParams) -> ColumnSample {
    let bx = f64::from(x);
    let bz = f64::from(z);

    let (wx, wz) = domain_warp_2d(
        seed ^ SALT_WARP_X,
        seed ^ SALT_WARP_Z,
        bx,
        bz,
        params.continent_wavelength * 0.55,
        params.continent_wavelength * 0.18,
    );

    let wl = params.continent_wavelength.max(400.0);
    // fBm sums octaves of bounded noise, so its own range is about `[-0.55, 0.55]`
    // rather than `[-1, 1]`. Uncompressed, that kept continents, erosion and relief
    // in the middle of every spline (`p50` base `Y ~ 65`, relief `~ 27` blocks) and
    // the alpine band the biome palette reserves above `Y = 142` never happened.
    // The gains below recover the full spline range; they are the shape of the
    // terrain, not a tuning knob.
    const CONTINENT_GAIN: f64 = 2.1;
    const EROSION_GAIN: f64 = 2.1;

    let continentalness = (fbm_2d(seed ^ SALT_CONTINENT, wx / wl, wz / wl, 5, 2.02, 0.5)
        * CONTINENT_GAIN)
        .clamp(-1.0, 1.0);
    let erosion = (fbm_2d(
        seed ^ SALT_EROSION,
        (wx + 811.0) / (wl * 0.58),
        (wz - 463.0) / (wl * 0.58),
        4,
        2.04,
        0.5,
    ) * EROSION_GAIN)
        .clamp(-1.0, 1.0);

    let base_y = continental_base_elevation(continentalness);
    let relief_amp = erosion_relief_amplitude(erosion) * params.relief_scale;

    // Ridged multifractal averages around `0.65`, so a plain `ridge * relief`
    // spends only the top third of the relief budget; the exponent stretches the
    // crests while keeping every value inside `[0, 1]`.
    let ridge = ridged_multifractal_2d(
        seed ^ SALT_RIDGES,
        wx / 540.0,
        wz / 540.0,
        5,
        2.08,
        1.85,
        params.ridge_sharpness,
    )
    .powf(1.45);
    let foothills_detail = fbm_2d(seed ^ SALT_DETAIL, bx / 110.0, bz / 110.0, 3, 2.1, 0.48);

    // Foothills rise with the coast and keep their full relief well inland; the
    // old `0.08..=1.0` ramp flattened everything beyond the shoreline.
    let land_factor = ((continentalness + 0.16) / 0.28).clamp(0.15, 1.0);
    let uncarved_y = base_y + (ridge * relief_amp * land_factor) + (foothills_detail * 4.5);

    let river = sample_river(seed, bx, bz, continentalness, params.river_width);
    let carved_y = apply_river_carving(uncarved_y, river, params.valley_carving);

    let max_y = WORLD_MIN_Y + WORLD_HEIGHT - 8;
    let surface_y = (carved_y.round() as i32).clamp(WORLD_MIN_Y + 6, max_y);

    ColumnSample {
        surface_y,
        continentalness,
        erosion,
        ridge,
        river_channel: river.channel_mask,
    }
}

pub struct RealisticChunkGenerator {
    pub bedrock: BlockKey,
    pub deepslate: BlockKey,
    pub stone: BlockKey,
    pub water: BlockKey,
}

impl ChunkGenerator for RealisticChunkGenerator {
    fn vanilla_stages(&self) -> VanillaStages {
        VanillaStages {
            surface: true,
            carvers: true,
            structures: true,
            features: true,
        }
    }

    fn build_terrain(&self, chunk: &mut dyn ChunkAccess) {
        let bedrock_state = chunk.state(self.bedrock);
        let deepslate_state = chunk.state(self.deepslate);
        let stone_state = chunk.state(self.stone);
        let water_state = chunk.state(self.water);

        let seed = chunk.seed();
        let min_y = chunk.min_y();
        let top_limit = min_y + chunk.height() - 1;
        let sea_y = SEA_LEVEL.min(top_limit);
        let base_x = chunk.pos().x * 16;
        let base_z = chunk.pos().z * 16;
        let params = current_params();

        // One height every 4 blocks, 5x5 corners for the 16x16 column: the bilinear
        // grid the per-block pass interpolates, so the full continental/erosion/river
        // sample runs 25 times per chunk instead of 256.
        let mut grid_h = [[0.0_f64; 5]; 5];
        for (gx, row) in grid_h.iter_mut().enumerate() {
            for (gz, cell) in row.iter_mut().enumerate() {
                let wx = base_x + (gx as i32) * 4;
                let wz = base_z + (gz as i32) * 4;
                *cell = f64::from(sample_column_with_params(seed, wx, wz, params).surface_y);
            }
        }

        for dx in 0..16_i32 {
            let gx = (dx / 4) as usize;
            let tx = f64::from(dx % 4) * 0.25;
            let x = base_x + dx;

            for dz in 0..16_i32 {
                let gz = (dz / 4) as usize;
                let tz = f64::from(dz % 4) * 0.25;
                let z = base_z + dz;

                let h0 = grid_h[gx][gz] + tx * (grid_h[gx + 1][gz] - grid_h[gx][gz]);
                let h1 = grid_h[gx][gz + 1] + tx * (grid_h[gx + 1][gz + 1] - grid_h[gx][gz + 1]);
                let micro = fbm_2d(
                    seed ^ SALT_DETAIL,
                    f64::from(x) / 28.0,
                    f64::from(z) / 28.0,
                    2,
                    2.0,
                    0.5,
                ) * 1.35;
                let surface_y =
                    ((h0 + tz * (h1 - h0) + micro).round() as i32).clamp(min_y + 4, top_limit);

                let col_hash = hash2d(seed, i64::from(x), i64::from(z));
                let bedrock_roof = min_y + ((col_hash & 0x3) as i32);
                let deepslate_roof = DEEPSLATE_TOP_Y - (((col_hash >> 4) & 0x7) as i32);

                for y in min_y..=surface_y {
                    let state = if y <= bedrock_roof {
                        bedrock_state
                    } else if y <= deepslate_roof {
                        deepslate_state
                    } else {
                        stone_state
                    };
                    chunk.set_block([x, y, z], state);
                }

                if surface_y < sea_y {
                    for y in (surface_y + 1)..=sea_y {
                        chunk.set_block([x, y, z], water_state);
                    }
                }
            }
        }
    }
}

pub struct ContinentalBiomeSource;

impl BiomeSource for ContinentalBiomeSource {
    fn possible_biomes(&self) -> Vec<String> {
        PALETTE_BIOMES.iter().map(|&id| String::from(id)).collect()
    }

    fn noise_biome(&self, [qx, _qy, qz]: [i32; 3], seed: i64) -> u16 {
        let bx = qx * 4 + 2;
        let bz = qz * 4 + 2;
        let params = current_params();
        let col = sample_column_with_params(seed, bx, bz, params);
        let climate = sample_climate(seed, f64::from(bx), f64::from(bz));
        classify_biome_index(col, climate)
    }
}

pub struct TectonicReliefDensityType;

/// The decoded `realistic_terrain:tectonic_relief` node.
///
/// Crate-visible so `src/tests.rs` can check it against the trait's contract (`fill` must
/// equal `sample` at every position, every value inside `range`).
pub(crate) struct TectonicReliefNode {
    scale: f64,
    ridge_gain: f64,
}

impl TectonicReliefNode {
    /// The node `decode` builds when the JSON leaves both options at their defaults.
    #[cfg(test)]
    pub(crate) fn with_defaults() -> Self {
        Self {
            scale: 1.0,
            ridge_gain: 1.25,
        }
    }
}

impl DensityFunctionType for TectonicReliefDensityType {
    fn decode(&self, json: &str) -> Result<Arc<dyn DensityFunction>, String> {
        let obj: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let scale = obj
            .get("scale")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(1.0);
        let ridge_gain = obj
            .get("ridge_gain")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(1.25);

        if !(0.1..=10.0).contains(&scale) {
            return Err("realistic_terrain:tectonic_relief `scale` must be in 0.1..=10.0".into());
        }
        if !(0.2..=4.0).contains(&ridge_gain) {
            return Err(
                "realistic_terrain:tectonic_relief `ridge_gain` must be in 0.2..=4.0".into(),
            );
        }
        Ok(Arc::new(TectonicReliefNode { scale, ridge_gain }))
    }
}

/// The node's value at one column.
///
/// The API requires a density value to be a pure function of the seed and the position on every
/// thread, run and machine, never to panic and never to be NaN. This is exactly that: a pure
/// function of the column sample, clamped into the range the trait reports.
fn tectonic_value(seed: i64, x: i32, z: i32, scale: f64, ridge_gain: f64) -> f32 {
    let mut params = current_params();
    params.continent_wavelength *= scale;
    params.relief_scale *= ridge_gain;
    let col = sample_column_with_params(seed, x, z, params);
    (((col.surface_y - SEA_LEVEL) as f32) / 128.0).clamp(-1.5, 1.5)
}

impl DensityFunction for TectonicReliefNode {
    fn range(&self) -> [f32; 2] {
        [-1.5, 1.5]
    }

    fn varies_with_y(&self) -> bool {
        false
    }

    fn sample(&self, [x, _, z]: [i32; 3], seed: i64) -> f32 {
        tectonic_value(seed, x, z, self.scale, self.ridge_gain)
    }

    /// The default asks [`sample`](Self::sample) for every slot of the volume, and each sample
    /// costs a whole column sample (continental fBm, ridged multifractal, domain warp, river
    /// network). A density graph is read per chunk — and by far terrain, structure heights,
    /// climate and aquifers — so that adds up on the worldgen workers.
    ///
    /// The value never depends on y ([`varies_with_y`](Self::varies_with_y) is false), so one
    /// column is computed and repeated down every y of the buffer: identical values, a fraction
    /// of the work. The layout is the API's own — y fastest, then x, then z — and every slot is
    /// written, as the trait requires.
    fn fill(
        &self,
        origin: [i32; 3],
        step: [i32; 3],
        count: [usize; 3],
        seed: i64,
        out: &mut [f32],
    ) {
        debug_assert_eq!(
            out.len(),
            count[0] * count[1] * count[2],
            "fill must write exactly count[0] * count[1] * count[2] slots"
        );
        let mut index = 0;
        for z in 0..count[2] {
            let wz = origin[2].wrapping_add((z as i32).wrapping_mul(step[2]));
            for x in 0..count[0] {
                let wx = origin[0].wrapping_add((x as i32).wrapping_mul(step[0]));
                let value = tectonic_value(seed, wx, wz, self.scale, self.ridge_gain);
                out[index..index + count[1]].fill(value);
                index += count[1];
            }
        }
    }
}
