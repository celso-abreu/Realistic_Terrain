//! Deterministic 14-biome climate & hypsometric classifier for native worldgen workers.

use crate::constants::{
    SALT_CONTINENT, SALT_EROSION, SALT_HUMIDITY, SALT_TEMP, SALT_WARP_X, SALT_WARP_Z, SEA_LEVEL,
};
use crate::generator::ColumnSample;
use crate::noise::{domain_warp_2d, fbm_2d};

pub const PALETTE_BIOMES: [&str; 14] = [
    "minecraft:deep_cold_ocean",       // 0
    "minecraft:ocean",                 // 1
    "minecraft:beach",                 // 2
    "minecraft:stony_shore",           // 3
    "minecraft:river",                 // 4
    "minecraft:plains",                // 5
    "minecraft:meadow",                // 6
    "minecraft:forest",                // 7
    "minecraft:birch_forest",          // 8
    "minecraft:old_growth_pine_taiga", // 9
    "minecraft:windswept_hills",       // 10
    "minecraft:grove",                 // 11
    "minecraft:stony_peaks",           // 12
    "minecraft:jagged_peaks",          // 13
];

#[derive(Clone, Copy, Debug)]
pub struct ClimateSample {
    pub temperature: f64,
    pub humidity: f64,
}

#[inline]
pub fn sample_climate(seed: i64, block_x: f64, block_z: f64) -> ClimateSample {
    let (wx, wz) = domain_warp_2d(
        seed ^ SALT_WARP_X,
        seed ^ SALT_WARP_Z,
        block_x,
        block_z,
        1400.0,
        280.0,
    );
    let temperature = fbm_2d(seed ^ SALT_TEMP, wx / 2400.0, wz / 2400.0, 3, 2.0, 0.5);
    let humidity = fbm_2d(seed ^ SALT_HUMIDITY, wx / 1950.0, wz / 1950.0, 3, 2.0, 0.5);
    ClimateSample {
        temperature,
        humidity,
    }
}

pub fn classify_biome_index(col: ColumnSample, climate: ClimateSample) -> u16 {
    let y = col.surface_y;

    if col.river_channel > 0.42 && col.continentalness > -0.06 {
        return 4;
    }
    if y < SEA_LEVEL - 16 {
        return if climate.temperature < -0.15 { 0 } else { 1 };
    }
    if y < SEA_LEVEL {
        return 1;
    }
    if y <= SEA_LEVEL + 3 && col.continentalness < 0.06 {
        return if col.erosion < -0.15 { 3 } else { 2 };
    }
    if y >= 178 {
        return if climate.temperature > 0.25 { 12 } else { 13 };
    }
    if y >= 142 {
        return if climate.temperature < 0.15 { 11 } else { 10 };
    }
    if y >= 104 {
        if climate.temperature < -0.10 {
            return 9;
        }
        return if climate.humidity > 0.0 { 6 } else { 10 };
    }
    if climate.temperature < -0.25 {
        return 9;
    }
    if climate.humidity > 0.22 {
        return if climate.temperature > 0.15 { 8 } else { 7 };
    }
    if climate.humidity > -0.12 {
        return 7;
    }
    5
}

#[inline]
pub fn quick_continental_erosion(seed: i64, x: f64, z: f64, cont_scale: f64) -> (f64, f64) {
    let wl = (1850.0 * cont_scale).max(400.0);
    let cont = fbm_2d(seed ^ SALT_CONTINENT, x / wl, z / wl, 4, 2.02, 0.5);
    let eros = fbm_2d(
        seed ^ SALT_EROSION,
        x / (wl * 0.62),
        z / (wl * 0.62),
        3,
        2.05,
        0.5,
    );
    (cont, eros)
}
