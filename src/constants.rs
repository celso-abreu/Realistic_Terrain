//! Shared identifiers, elevation bounds, and default tectonic parameters.

pub const MOD_ID: &str = "realistic_terrain";

pub const GENERATOR_ID: &str = "frontier";
pub const GENERATOR_FULL_ID: &str = "realistic_terrain:frontier";

pub const BIOME_SOURCE_ID: &str = "continental_biomes";
pub const BIOME_SOURCE_FULL_ID: &str = "realistic_terrain:continental_biomes";

pub const DENSITY_FN_ID: &str = "tectonic_relief";
pub const DIMENSION_ID: &str = "frontier";
pub const OVERWORLD_REGION_ID: &str = "cordillera";

/// Standard Overworld build floor (`Y = -64`).
pub const WORLD_MIN_Y: i32 = -64;
/// Standard Overworld total build height (`-64..320` = `384` blocks).
pub const WORLD_HEIGHT: i32 = 384;
/// Ocean and lowland river water surface (`Y = 63`).
pub const SEA_LEVEL: i32 = 63;
/// Top of the deepslate-to-stone transition band.
pub const DEEPSLATE_TOP_Y: i32 = 8;

/// Default horizontal wavelength (in blocks) of continental tectonic plates.
pub const DEFAULT_CONTINENT_WAVELENGTH: f64 = 1850.0;
/// Default vertical relief multiplier (`1.0` = alpine peaks up to `Y ~ 248`).
pub const DEFAULT_RELIEF_SCALE: f64 = 1.0;
/// Default ridge sharpness exponent (`1.0..2.4`).
pub const DEFAULT_RIDGE_SHARPNESS: f64 = 1.35;
/// Default meandering river half-width parameter.
pub const DEFAULT_RIVER_WIDTH: f64 = 1.0;
/// Default valley erosion carving strength (`0.5..1.5`).
pub const DEFAULT_EROSE_STRENGTH: f64 = 1.0;

// Deterministic domain-separation salts for multi-layer worldgen sampling.
pub const SALT_CONTINENT: i64 = 0x517C_C1B7_2722_0A95;
pub const SALT_EROSION: i64 = 0x2545_F491_4F6C_DD1D;
pub const SALT_RIDGES: i64 = -0x61C8_8646_80B5_83EB;
pub const SALT_WARP_X: i64 = 0x3C6E_F372_FE94_F82B;
pub const SALT_WARP_Z: i64 = -0x5A82_7999_6EE3_C2D1;
pub const SALT_RIVER: i64 = 0x1F83_D9AB_FB41_BD6B;
pub const SALT_TEMP: i64 = 0x6A09_E667_F3BC_C908;
pub const SALT_HUMIDITY: i64 = -0x4498_517A_7B35_58C5;
pub const SALT_DETAIL: i64 = 0x3890_7D51_A4E2_119F;
