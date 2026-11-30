//! Monotone Cubic Hermite (`C¹` Fritsch–Carlson) terrain elevation & erosion splines.

use crate::constants::SEA_LEVEL;

/// Evaluates a 1D piecewise Monotone Cubic Hermite spline across strictly increasing `xs`.
pub fn eval_monotone_hermite<const N: usize>(xs: &[f64; N], ys: &[f64; N], x: f64) -> f64 {
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[N - 1] {
        return ys[N - 1];
    }

    let mut secants = [0.0_f64; N];
    let mut tangents = [0.0_f64; N];
    for i in 0..(N - 1) {
        let dx = (xs[i + 1] - xs[i]).max(1e-9);
        secants[i] = (ys[i + 1] - ys[i]) / dx;
    }

    tangents[0] = secants[0];
    tangents[N - 1] = secants[N - 2];
    for i in 1..(N - 1) {
        if secants[i - 1] * secants[i] <= 0.0 {
            tangents[i] = 0.0;
        } else {
            tangents[i] = 0.5 * (secants[i - 1] + secants[i]);
        }
    }

    for i in 0..(N - 1) {
        if secants[i].abs() < 1e-12 {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
        } else {
            let alpha = tangents[i] / secants[i];
            let beta = tangents[i + 1] / secants[i];
            let hypot_sq = alpha * alpha + beta * beta;
            if hypot_sq > 9.0 {
                let tau = 3.0 / hypot_sq.sqrt();
                tangents[i] = tau * alpha * secants[i];
                tangents[i + 1] = tau * beta * secants[i];
            }
        }
    }

    let mut seg = 0;
    for i in 0..(N - 1) {
        if x >= xs[i] && x <= xs[i + 1] {
            seg = i;
            break;
        }
    }

    let h = (xs[seg + 1] - xs[seg]).max(1e-9);
    let t = ((x - xs[seg]) / h).clamp(0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;

    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;

    h00 * ys[seg] + h10 * h * tangents[seg] + h01 * ys[seg + 1] + h11 * h * tangents[seg + 1]
}

/// Maps continentalness `[-1.0, 1.0]` to base crustal elevation in blocks relative to `Y = 0`.
pub fn continental_base_elevation(continentalness: f64) -> f64 {
    const XS: [f64; 7] = [-1.00, -0.45, -0.14, -0.04, 0.20, 0.55, 1.00];
    const YS: [f64; 7] = [18.0, 40.0, 59.0, SEA_LEVEL as f64, 71.0, 96.0, 142.0];
    eval_monotone_hermite(&XS, &YS, continentalness)
}

/// Maps erosion `[-1.0, 1.0]` (`-1.0` = young un-eroded tectonic uplift, `+1.0` = peneplain)
/// to local mountain relief amplitude in blocks (`[4.0, 118.0]`).
pub fn erosion_relief_amplitude(erosion: f64) -> f64 {
    const XS: [f64; 5] = [-1.0, -0.35, 0.15, 0.60, 1.0];
    const YS: [f64; 5] = [4.0, 14.0, 34.0, 74.0, 118.0];
    eval_monotone_hermite(&XS, &YS, -erosion)
}
