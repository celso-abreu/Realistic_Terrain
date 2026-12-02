//! Deterministic unit & invariant tests for the procedural terrain math engine.

use crate::biome_map::{PALETTE_BIOMES, classify_biome_index, sample_climate};
use crate::constants::{SEA_LEVEL, WORLD_HEIGHT, WORLD_MIN_Y};
use crate::generator::{TectonicReliefNode, sample_column_with_params};
use crate::hydrology::{RiverSample, apply_river_carving, sample_river};
use crate::noise::{domain_warp_2d, fbm_2d, gradient_noise_2d, hash2d, ridged_multifractal_2d};
use crate::settings::TerrainParams;
use crate::spline::{continental_base_elevation, erosion_relief_amplitude, eval_monotone_hermite};
use mod_api::DensityFunction;

#[test]
fn splitmix_hash_is_deterministic_and_avalanched() {
    let a = hash2d(1873, 100, -240);
    let b = hash2d(1873, 100, -240);
    let c = hash2d(1873, 101, -240);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn gradient_and_fbm_stay_strictly_bounded() {
    for i in -64..64 {
        let x = f64::from(i) * 1.37;
        let z = f64::from(i) * -0.91;
        let g = gradient_noise_2d(42, x, z);
        let f = fbm_2d(42, x, z, 5, 2.02, 0.5);
        assert!((-1.0..=1.0).contains(&g), "gradient out of bounds: {g}");
        assert!((-1.0..=1.0).contains(&f), "fbm out of bounds: {f}");
    }
}

#[test]
fn ridged_multifractal_stays_within_unit_interval() {
    for i in -40..40 {
        let r = ridged_multifractal_2d(
            99,
            f64::from(i) * 0.23,
            f64::from(i) * 0.41,
            5,
            2.08,
            1.85,
            1.4,
        );
        assert!((0.0..=1.0).contains(&r), "ridged out of [0, 1]: {r}");
    }
}

#[test]
fn domain_warp_shifts_coordinates_smoothly() {
    let (wx1, wz1) = domain_warp_2d(1, 2, 512.0, -256.0, 600.0, 120.0);
    let (wx2, wz2) = domain_warp_2d(1, 2, 513.0, -256.0, 600.0, 120.0);
    assert!((wx1 - 512.0).abs() <= 120.0);
    assert!((wz1 + 256.0).abs() <= 120.0);
    assert!((wx2 - wx1).abs() < 4.0);
    assert!((wz2 - wz1).abs() < 4.0);
}

#[test]
fn monotone_hermite_spline_never_overshoots_monotone_knots() {
    let xs = [-1.0, -0.4, 0.0, 0.5, 1.0];
    let ys = [10.0, 30.0, 63.0, 95.0, 150.0];
    let mut prev = ys[0];
    for step in 0..=200 {
        let x = -1.0 + 2.0 * (f64::from(step) / 200.0);
        let y = eval_monotone_hermite(&xs, &ys, x);
        assert!(
            y + 1e-9 >= prev,
            "spline lost monotonicity at x={x}: {prev} -> {y}"
        );
        prev = y;
    }
}

#[test]
fn continental_curve_crosses_sea_level_at_coastline() {
    let deep = continental_base_elevation(-0.95);
    let shore = continental_base_elevation(-0.04);
    let inland = continental_base_elevation(0.85);
    assert!(deep < f64::from(SEA_LEVEL) - 15.0);
    assert!((shore - f64::from(SEA_LEVEL)).abs() < 1e-6);
    assert!(inland > f64::from(SEA_LEVEL) + 50.0);
}

#[test]
fn low_erosion_produces_taller_mountains_than_high_erosion() {
    let young_cordillera = erosion_relief_amplitude(-0.9);
    let eroded_peneplain = erosion_relief_amplitude(0.9);
    assert!(young_cordillera > eroded_peneplain * 4.0);
}

#[test]
fn deep_ocean_suppresses_river_carving() {
    let r = sample_river(777, 120.0, -340.0, -0.65, 1.0);
    assert_eq!(r.channel_mask, 0.0);
    assert_eq!(r.valley_mask, 0.0);
}

#[test]
fn full_river_channel_excavates_below_sea_level() {
    let fake_river = RiverSample {
        channel_mask: 1.0,
        valley_mask: 1.0,
        target_bed_y: f64::from(SEA_LEVEL) - 5.0,
    };
    let carved = apply_river_carving(135.0, fake_river, 1.0);
    assert!(carved < f64::from(SEA_LEVEL) - 4.0);
}

#[test]
fn column_sampling_stays_within_world_height_bounds_and_is_reproducible() {
    let params = TerrainParams::default();
    let max_y = WORLD_MIN_Y + WORLD_HEIGHT - 8;
    for cx in -12..=12 {
        for cz in -12..=12 {
            let s1 = sample_column_with_params(2026, cx * 97, cz * 89, params);
            let s2 = sample_column_with_params(2026, cx * 97, cz * 89, params);
            assert_eq!(s1.surface_y, s2.surface_y);
            assert!((WORLD_MIN_Y + 6..=max_y).contains(&s1.surface_y));
        }
    }
}

#[test]
fn biome_classifier_always_returns_valid_palette_index() {
    let params = TerrainParams::default();
    for i in -30..=30 {
        let bx = i * 211;
        let bz = -i * 173;
        let col = sample_column_with_params(9001, bx, bz, params);
        let clim = sample_climate(9001, f64::from(bx), f64::from(bz));
        let idx = classify_biome_index(col, clim) as usize;
        assert!(idx < PALETTE_BIOMES.len());
    }
}

/// Terrain shape, not just bounds: the engine must reach the whole elevation
/// range the biome palette and the README promise, or the alpine biomes and the
/// `VanillaStages` surface rules never see a mountain.
#[test]
fn continental_gain_recovers_the_full_spline_range() {
    let params = TerrainParams::default();
    let mut samples: Vec<i32> = Vec::new();
    for cz in -60..60 {
        for cx in -60..60 {
            samples.push(sample_column_with_params(2026, cx * 64, cz * 64, params).surface_y);
        }
    }
    samples.sort_unstable();
    let n = samples.len();
    let min = samples[0];
    let max = samples[n - 1];
    let p50 = samples[n / 2];
    let land = samples.iter().filter(|&&y| y >= SEA_LEVEL).count() as f64 / n as f64;
    let alpine = samples.iter().filter(|&&y| y >= 142).count() as f64 / n as f64;
    let peaks = samples.iter().filter(|&&y| y >= 178).count() as f64 / n as f64;

    assert!(
        max >= 170,
        "highest point only {max}: the alpine band is unreachable"
    );
    assert!(
        min < SEA_LEVEL - 10,
        "no deep water in 120x120 samples (min {min})"
    );
    assert!(
        (55..=90).contains(&p50),
        "median height {p50} is not a coastline-ish land level"
    );
    assert!(
        (0.45..0.85).contains(&land),
        "land share {land:.2} is out of range"
    );
    assert!(
        (0.005..0.08).contains(&alpine),
        "alpine share {alpine:.4} is out of range"
    );
    assert!(
        peaks < 0.02,
        "peaks share {peaks:.4}: summits must stay rare"
    );
}

#[test]
fn rivers_at_sea_level_or_below_only_exist_inland() {
    // `sample_river` must leave deep ocean alone: no channel or valley masks there.
    for step in -20..20 {
        let x = f64::from(step) * 137.0;
        let r = sample_river(2026, x, x * 0.5, -0.3, 1.0);
        assert_eq!(r.channel_mask, 0.0);
        assert_eq!(r.valley_mask, 0.0);
    }
}

#[test]
fn terrain_params_change_the_shape() {
    let flat = TerrainParams {
        relief_scale: 0.4,
        ..TerrainParams::default()
    };
    let tall = TerrainParams {
        relief_scale: 2.2,
        ..TerrainParams::default()
    };
    let mut flat_max = i32::MIN;
    let mut tall_max = i32::MIN;
    for i in 0..400 {
        let x = i * 137;
        let z = -i * 89;
        flat_max = flat_max.max(sample_column_with_params(7, x, z, flat).surface_y);
        tall_max = tall_max.max(sample_column_with_params(7, x, z, tall).surface_y);
    }
    assert!(
        tall_max > flat_max + 20,
        "relief_scale had no effect: {flat_max} vs {tall_max}"
    );
}

#[test]
fn density_fill_agrees_with_sample_on_every_slot() {
    // The API's contract for `DensityFunction::fill`, and the reason this node overrides it:
    // `fill` must produce what `sample` produces at each position, in the API's buffer layout
    // (y fastest, then x, then z), must write every slot however dirty the buffer arrives, and
    // every value must be finite and inside the range the node reports.
    let node = TectonicReliefNode::with_defaults();
    let origin = [1_037, -48, -2_113];
    let step = [7, 11, 5];
    let count = [3usize, 4, 2];
    let seed = 2026;
    let mut out = vec![f32::NAN; count[0] * count[1] * count[2]];
    node.fill(origin, step, count, seed, &mut out);

    let mut expected = Vec::with_capacity(out.len());
    for z in 0..count[2] {
        for x in 0..count[0] {
            for y in 0..count[1] {
                let at = [
                    origin[0] + (x as i32) * step[0],
                    origin[1] + (y as i32) * step[1],
                    origin[2] + (z as i32) * step[2],
                ];
                expected.push(node.sample(at, seed));
            }
        }
    }

    assert_eq!(out, expected, "fill and sample disagree");
    let [min, max] = node.range();
    assert!(
        out.iter().all(|value| value.is_finite()),
        "a density value is not finite"
    );
    assert!(
        out.iter().all(|value| *value >= min && *value <= max),
        "a density value left the range the node reports"
    );
    assert!(
        out.iter().all(|value| !value.is_nan()),
        "a slot was left unwritten"
    );
}
