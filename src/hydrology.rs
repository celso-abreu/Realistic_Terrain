//! Continuous meandering river networks & valley bank carving.

use crate::constants::{SALT_RIVER, SALT_WARP_X, SALT_WARP_Z, SEA_LEVEL};
use crate::noise::{domain_warp_2d, fbm_2d};

#[derive(Clone, Copy, Debug)]
pub struct RiverSample {
    pub channel_mask: f64,
    pub valley_mask: f64,
    pub target_bed_y: f64,
}

#[inline]
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Samples the meandering river & alluvial valley profile at world block `(x, z)`.
pub fn sample_river(
    seed: i64,
    x: f64,
    z: f64,
    continentalness: f64,
    river_width_scale: f64,
) -> RiverSample {
    if continentalness <= -0.12 {
        return RiverSample {
            channel_mask: 0.0,
            valley_mask: 0.0,
            target_bed_y: SEA_LEVEL as f64 - 5.0,
        };
    }

    let (wx, wz) = domain_warp_2d(seed ^ SALT_WARP_X, seed ^ SALT_WARP_Z, x, z, 620.0, 195.0);
    let raw = fbm_2d(seed ^ SALT_RIVER, wx / 1180.0, wz / 1180.0, 3, 2.05, 0.48).abs();

    let width = river_width_scale.clamp(0.4, 2.5);
    let channel_half = 0.0165 * width;
    let valley_half = 0.085 * width;

    let inland_fade = smoothstep(-0.12, 0.03, continentalness);
    let channel_mask = (1.0 - smoothstep(0.0, channel_half, raw)) * inland_fade;
    let valley_mask = (1.0 - smoothstep(channel_half * 0.6, valley_half, raw)) * inland_fade;
    let target_bed_y = (SEA_LEVEL as f64 - 5.0) + (1.0 - channel_mask) * 4.5;

    RiverSample {
        channel_mask,
        valley_mask,
        target_bed_y,
    }
}

#[inline]
pub fn apply_river_carving(raw_height: f64, river: RiverSample, valley_strength: f64) -> f64 {
    if river.valley_mask <= 1e-5 {
        return raw_height;
    }
    let strength = valley_strength.clamp(0.2, 1.5);
    let floodplain_y = (SEA_LEVEL as f64 + 3.5).min(raw_height);
    let valley_blend = (river.valley_mask * 0.82 * strength).clamp(0.0, 0.94);
    let after_valley = raw_height + (floodplain_y - raw_height) * valley_blend;

    let channel_blend = river.channel_mask.clamp(0.0, 1.0);
    after_valley + (river.target_bed_y - after_valley) * channel_blend
}
