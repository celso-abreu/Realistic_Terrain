//! Deterministic, zero-allocation 2D/3D procedural noise primitives (`Send + Sync`).
//!
//! Designed for parallel execution on Horizon's native worldgen worker threads:
//! no global mutable state, no heap allocations, and exact bit-reproducibility across platforms.

use std::f64::consts::FRAC_1_SQRT_2;

/// SplitMix64 mixing step producing a high-avalanche 64-bit hash from `(seed, x, z)`.
#[inline]
pub fn hash2d(seed: i64, x: i64, z: i64) -> u64 {
    let mut h = (seed as u64)
        .wrapping_add((x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add((z as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Quintic Perlin fade curve `6t^5 - 15t^4 + 10t^3` with continuous 1st and 2nd derivatives.
#[inline]
pub fn quintic_fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + t * (b - a)
}

/// Evaluates 12-direction 2D gradient dot product on lattice corner `(ix, iz)`.
#[inline]
fn grad2d(seed: i64, ix: i64, iz: i64, dx: f64, dz: f64) -> f64 {
    const GRADS: [(f64, f64); 12] = [
        (1.0, 0.0),
        (-1.0, 0.0),
        (0.0, 1.0),
        (0.0, -1.0),
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
        (-FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
        (0.866_025_40, 0.5),
        (-0.866_025_40, 0.5),
        (0.5, -0.866_025_40),
        (-0.5, -0.866_025_40),
    ];
    let idx = (hash2d(seed, ix, iz) % 12) as usize;
    let (gx, gz) = GRADS[idx];
    gx * dx + gz * dz
}

/// Smooth 2D gradient noise normalized tightly inside `[-1.0, 1.0]`.
#[inline]
pub fn gradient_noise_2d(seed: i64, x: f64, z: f64) -> f64 {
    let x0 = x.floor();
    let z0 = z.floor();
    let ix = x0 as i64;
    let iz = z0 as i64;
    let fx = x - x0;
    let fz = z - z0;

    let u = quintic_fade(fx);
    let v = quintic_fade(fz);

    let n00 = grad2d(seed, ix, iz, fx, fz);
    let n10 = grad2d(seed, ix + 1, iz, fx - 1.0, fz);
    let n01 = grad2d(seed, ix, iz + 1, fx, fz - 1.0);
    let n11 = grad2d(seed, ix + 1, iz + 1, fx - 1.0, fz - 1.0);

    let nx0 = lerp(n00, n10, u);
    let nx1 = lerp(n01, n11, u);
    (lerp(nx0, nx1, v) * 1.38).clamp(-1.0, 1.0)
}

/// Multi-octave Fractional Brownian Motion (`fBm`) returning values in `[-1.0, 1.0]`.
pub fn fbm_2d(seed: i64, x: f64, z: f64, octaves: u32, lacunarity: f64, persistence: f64) -> f64 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut norm = 0.0;
    let mut freq = 1.0;

    for oct in 0..octaves {
        let oct_seed = seed.wrapping_add((oct as i64).wrapping_mul(0x632B_E59B_D9B4_E019));
        let rx = x * freq * 0.984_807_75 - z * freq * 0.173_648_18;
        let rz = x * freq * 0.173_648_18 + z * freq * 0.984_807_75;
        sum += amp * gradient_noise_2d(oct_seed, rx, rz);
        norm += amp;
        amp *= persistence;
        freq *= lacunarity;
    }

    if norm > 0.0 {
        (sum / norm).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Ridged Multifractal noise (`[0.0, 1.0]`) for sharp tectonic mountain crests & arêtes.
pub fn ridged_multifractal_2d(
    seed: i64,
    x: f64,
    z: f64,
    octaves: u32,
    lacunarity: f64,
    gain: f64,
    sharpness: f64,
) -> f64 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut freq = 1.0;
    let mut weight = 1.0;
    let exp = sharpness.clamp(0.8, 2.8);

    for oct in 0..octaves {
        let oct_seed = seed.wrapping_add((oct as i64).wrapping_mul(0x517C_C1B7_2722_0A95));
        let rx = x * freq * 0.965_925_83 + z * freq * 0.258_819_05;
        let rz = -x * freq * 0.258_819_05 + z * freq * 0.965_925_83;
        let raw = gradient_noise_2d(oct_seed, rx, rz);
        let signal = (1.0 - raw.abs()).max(0.0).powf(exp);
        let weighted = signal * weight;
        sum += weighted * amp;
        norm += amp;
        weight = (weighted * gain).clamp(0.15, 1.0);
        freq *= lacunarity;
        amp *= 0.5;
    }

    if norm > 0.0 {
        (sum / norm).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Applies organic 2D domain warping so coastlines, mountain chains, and river valleys bend naturally.
#[inline]
pub fn domain_warp_2d(
    seed_x: i64,
    seed_z: i64,
    x: f64,
    z: f64,
    wavelength: f64,
    amplitude: f64,
) -> (f64, f64) {
    let inv = 1.0 / wavelength.max(1.0);
    let wx = fbm_2d(seed_x, x * inv, z * inv, 3, 2.03, 0.5);
    let wz = fbm_2d(seed_z, (x + 317.0) * inv, (z - 193.0) * inv, 3, 2.03, 0.5);
    (x + wx * amplitude, z + wz * amplitude)
}
