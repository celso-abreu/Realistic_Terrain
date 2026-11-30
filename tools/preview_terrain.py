#!/usr/bin/env python3
"""Zero-dependency, seed-exact terrain preview renderer (hypsometric + hillshaded PNG).

This is a line-by-line port of the engine's sampling path in `src/`:
`generator::sample_column_with_params` (domain warp, continental fBm, erosion,
ridged multifractal, foothills detail), `spline::{continental_base_elevation,
erosion_relief_amplitude}` and `hydrology::{sample_river, apply_river_carving}`.
A preview therefore shows the terrain the mod generates for that seed, not an
artistic approximation. If you change the shape constants in `src/`, change them
here too (`CONTINENT_GAIN`, `EROSION_GAIN`, `RIDGE_EXPONENT`) and the salts.

Pure Python is deliberately slow rather than approximate: expect roughly 3-4k
samples per second (a 256x256 map takes ~20 s, a 512x512 one ~80 s).
"""

from __future__ import annotations

import argparse
import math
from pathlib import Path
import struct
import zlib

SEA_LEVEL = 63
MASK64 = (1 << 64) - 1

GRADS = [
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (0.70710678, 0.70710678),
    (-0.70710678, 0.70710678),
    (0.70710678, -0.70710678),
    (-0.70710678, -0.70710678),
    (0.86602540, 0.5),
    (-0.86602540, 0.5),
    (0.5, -0.86602540),
    (-0.5, -0.86602540),
]


def hash2d(seed: int, x: int, z: int) -> int:
    h = (
        (seed & MASK64)
        + ((x & MASK64) * 0x9E3779B97F4A7C15)
        + ((z & MASK64) * 0xBF58476D1CE4E5B9)
    ) & MASK64
    h = ((h ^ (h >> 30)) * 0xBF58476D1CE4E5B9) & MASK64
    h = ((h ^ (h >> 27)) * 0x94D049BB133111EB) & MASK64
    return (h ^ (h >> 31)) & MASK64


def grad_noise_2d(seed: int, x: float, z: float) -> float:
    ix = math.floor(x)
    iz = math.floor(z)
    fx = x - ix
    fz = z - iz
    u = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0)
    v = fz * fz * fz * (fz * (fz * 6.0 - 15.0) + 10.0)

    def dot(cx: int, cz: int, dx: float, dz: float) -> float:
        gx, gz = GRADS[hash2d(seed, cx, cz) % 12]
        return gx * dx + gz * dz

    n00 = dot(ix, iz, fx, fz)
    n10 = dot(ix + 1, iz, fx - 1.0, fz)
    n01 = dot(ix, iz + 1, fx, fz - 1.0)
    n11 = dot(ix + 1, iz + 1, fx - 1.0, fz - 1.0)
    nx0 = n00 + u * (n10 - n00)
    nx1 = n01 + u * (n11 - n01)
    return max(-1.0, min(1.0, (nx0 + v * (nx1 - nx0)) * 1.38))


def fbm_2d(
    seed: int,
    x: float,
    z: float,
    octaves: int = 4,
    lacunarity: float = 2.02,
    persistence: float = 0.5,
) -> float:
    """`src/noise.rs::fbm_2d`, octave by octave, including the per-octave rotation."""
    s = 0.0
    amp = 1.0
    norm = 0.0
    freq = 1.0
    for octv in range(octaves):
        oseed = (seed + octv * 0x632BE59BD9B4E019) & MASK64
        rx = x * freq * 0.98480775 - z * freq * 0.17364818
        rz = x * freq * 0.17364818 + z * freq * 0.98480775
        s += amp * grad_noise_2d(oseed, rx, rz)
        norm += amp
        amp *= persistence
        freq *= lacunarity
    return max(-1.0, min(1.0, s / norm)) if norm > 0.0 else 0.0


def ridged_2d(
    seed: int,
    x: float,
    z: float,
    octaves: int = 4,
    lacunarity: float = 2.08,
    gain: float = 1.85,
    sharpness: float = 1.35,
) -> float:
    """`src/noise.rs::ridged_multifractal_2d`, with its own rotation and weighting."""
    s = 0.0
    amp = 0.5
    norm = 0.0
    freq = 1.0
    weight = 1.0
    exp = max(0.8, min(2.8, sharpness))
    for octv in range(octaves):
        oseed = (seed + octv * 0x517CC1B727220A95) & MASK64
        rx = x * freq * 0.96592583 + z * freq * 0.25881905
        rz = -x * freq * 0.25881905 + z * freq * 0.96592583
        raw = grad_noise_2d(oseed, rx, rz)
        sig = max(0.0, 1.0 - abs(raw)) ** exp
        w = sig * weight
        s += w * amp
        norm += amp
        weight = max(0.15, min(1.0, w * gain))
        freq *= lacunarity
        amp *= 0.5
    return max(0.0, min(1.0, s / norm)) if norm > 0.0 else 0.0


def domain_warp_2d(seed_x: int, seed_z: int, x: float, z: float, wavelength: float, amplitude: float):
    """`src/noise.rs::domain_warp_2d`."""
    inv = 1.0 / max(1.0, wavelength)
    wx = fbm_2d(seed_x, x * inv, z * inv, 3, 2.03, 0.5)
    wz = fbm_2d(seed_z, (x + 317.0) * inv, (z - 193.0) * inv, 3, 2.03, 0.5)
    return x + wx * amplitude, z + wz * amplitude


def monotone_hermite(xs, ys, x: float) -> float:
    """`src/spline.rs::eval_monotone_hermite` (Fritsch-Carlson tangents)."""
    n = len(xs)
    if x <= xs[0]:
        return ys[0]
    if x >= xs[-1]:
        return ys[-1]
    sec = [(ys[i + 1] - ys[i]) / max(1e-9, xs[i + 1] - xs[i]) for i in range(n - 1)]
    tan = [0.0] * n
    tan[0] = sec[0]
    tan[-1] = sec[-2]
    for i in range(1, n - 1):
        tan[i] = 0.0 if sec[i - 1] * sec[i] <= 0.0 else 0.5 * (sec[i - 1] + sec[i])
    for i in range(n - 1):
        if abs(sec[i]) < 1e-12:
            tan[i] = 0.0
            tan[i + 1] = 0.0
        else:
            alpha = tan[i] / sec[i]
            beta = tan[i + 1] / sec[i]
            if alpha * alpha + beta * beta > 9.0:
                tau = 3.0 / math.hypot(alpha, beta)
                tan[i] = tau * alpha * sec[i]
                tan[i + 1] = tau * beta * sec[i]
    seg = 0
    for i in range(n - 1):
        if xs[i] <= x <= xs[i + 1]:
            seg = i
            break
    h = max(1e-9, xs[seg + 1] - xs[seg])
    t = max(0.0, min(1.0, (x - xs[seg]) / h))
    t2 = t * t
    t3 = t2 * t
    return (
        (2.0 * t3 - 3.0 * t2 + 1.0) * ys[seg]
        + (t3 - 2.0 * t2 + t) * h * tan[seg]
        + (-2.0 * t3 + 3.0 * t2) * ys[seg + 1]
        + (t3 - t2) * h * tan[seg + 1]
    )


def continental_base_elevation(continentalness: float) -> float:
    """`src/spline.rs::continental_base_elevation`."""
    xs = [-1.00, -0.45, -0.14, -0.04, 0.20, 0.55, 1.00]
    ys = [18.0, 40.0, 59.0, float(SEA_LEVEL), 71.0, 96.0, 142.0]
    return monotone_hermite(xs, ys, continentalness)


def erosion_relief_amplitude(erosion: float) -> float:
    """`src/spline.rs::erosion_relief_amplitude` (note the negated argument)."""
    xs = [-1.0, -0.35, 0.15, 0.60, 1.0]
    ys = [4.0, 14.0, 34.0, 74.0, 118.0]
    return monotone_hermite(xs, ys, -erosion)


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


# `src/constants.rs` domain-separation salts.
SALT_CONTINENT = 0x517C_C1B7_2722_0A95
SALT_EROSION = 0x2545_F491_4F6C_DD1D
SALT_RIDGES = -0x61C8_8646_80B5_83EB
SALT_WARP_X = 0x3C6E_F372_FE94_F82B
SALT_WARP_Z = -0x5A82_7999_6EE3_C2D1
SALT_RIVER = 0x1F83_D9AB_FB41_BD6B
SALT_DETAIL = 0x3890_7D51_A4E2_119F

# `src/generator.rs` shape gains (same constants as the engine).
CONTINENT_GAIN = 2.1
EROSION_GAIN = 2.1
RIDGE_EXPONENT = 1.45
CONTINENT_WAVELENGTH = 1850.0


def signed(value: int) -> int:
    """Wraps a Python int into the `i64` Rust uses for the salts."""
    value &= MASK64
    return value - (1 << 64) if value >= (1 << 63) else value


def sample_height(seed: int, x: float, z: float) -> tuple[float, float]:
    """Port of `generator::sample_column_with_params` + `hydrology::sample_river`.

    Returns `(surface_y, river_channel_mask)`. Keep in step with `src/`; the
    engine is the reference and `tests.rs` guards it.
    """
    wx, wz = domain_warp_2d(
        signed(seed ^ SALT_WARP_X),
        signed(seed ^ SALT_WARP_Z),
        x,
        z,
        CONTINENT_WAVELENGTH * 0.55,
        CONTINENT_WAVELENGTH * 0.18,
    )
    wl = max(400.0, CONTINENT_WAVELENGTH)
    cont = max(
        -1.0,
        min(
            1.0,
            fbm_2d(signed(seed ^ SALT_CONTINENT), wx / wl, wz / wl, 5, 2.02, 0.5)
            * CONTINENT_GAIN,
        ),
    )
    eros = max(
        -1.0,
        min(
            1.0,
            fbm_2d(
                signed(seed ^ SALT_EROSION),
                (wx + 811.0) / (wl * 0.58),
                (wz - 463.0) / (wl * 0.58),
                4,
                2.04,
                0.5,
            )
            * EROSION_GAIN,
        ),
    )

    base_y = continental_base_elevation(cont)
    relief_amp = erosion_relief_amplitude(eros)
    ridge = (
        ridged_2d(signed(seed ^ SALT_RIDGES), wx / 540.0, wz / 540.0, 5, 2.08, 1.85, 1.35)
        ** RIDGE_EXPONENT
    )
    detail = fbm_2d(signed(seed ^ SALT_DETAIL), x / 110.0, z / 110.0, 3, 2.1, 0.48)
    land_factor = max(0.15, min(1.0, (cont + 0.16) / 0.28))
    h = base_y + ridge * relief_amp * land_factor + detail * 4.5

    # Rivers: `hydrology::sample_river` + `apply_river_carving`, defaults.
    river_mask = 0.0
    if cont > -0.12:
        rwx, rwz = domain_warp_2d(
            signed(seed ^ SALT_WARP_X), signed(seed ^ SALT_WARP_Z), x, z, 620.0, 195.0
        )
        raw = abs(fbm_2d(signed(seed ^ SALT_RIVER), rwx / 1180.0, rwz / 1180.0, 3, 2.05, 0.48))
        inland = smoothstep(-0.12, 0.03, cont)
        channel_half = 0.0165
        valley_half = 0.085
        channel_mask = (1.0 - smoothstep(0.0, channel_half, raw)) * inland
        valley_mask = (1.0 - smoothstep(channel_half * 0.6, valley_half, raw)) * inland
        bed_y = (SEA_LEVEL - 5.0) + (1.0 - channel_mask) * 4.5
        if valley_mask > 1e-5:
            floodplain = min(SEA_LEVEL + 3.5, h)
            h = h + (floodplain - h) * max(0.0, min(0.94, valley_mask * 0.82))
            h = h + (bed_y - h) * max(0.0, min(1.0, channel_mask))
        river_mask = channel_mask
    return h, river_mask


def hypsometric_rgb(h: float, river: float, shade: float) -> tuple[int, int, int]:
    if h < SEA_LEVEL:
        depth = min(1.0, (SEA_LEVEL - h) / 42.0)
        return (int(42 - 24 * depth), int(126 - 68 * depth), int(186 - 72 * depth))
    if river > 0.45:
        base = (48, 152, 204)
    elif h < SEA_LEVEL + 3.0:
        base = (214, 198, 146)
    elif h < 104.0:  # plains, meadows, forests
        base = (74, 138, 68)
    elif h < 142.0:  # windswept hills, taiga slopes
        base = (52, 102, 54)
    elif h < 178.0:  # grove / stony peaks band
        base = (122, 118, 110)
    else:  # jagged peaks, snow
        base = (238, 244, 250)
    return (
        max(0, min(255, int(base[0] * shade))),
        max(0, min(255, int(base[1] * shade))),
        max(0, min(255, int(base[2] * shade))),
    )


def write_png(path: Path, w: int, h: int, rows_rgb: bytes) -> None:
    def chunk(ctype: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(ctype + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + ctype + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(rows_rgb, 6))
        + chunk(b"IEND", b"")
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--size", type=int, default=256, help="Image width/height in pixels")
    parser.add_argument("--step", type=float, default=12.0, help="Blocks per pixel")
    parser.add_argument("--out", type=Path, default=Path("target/terrain_preview.png"))
    parser.add_argument(
        "--stats",
        action="store_true",
        help="Print land/ocean/alpine/river shares of the sampled region",
    )
    args = parser.parse_args()

    n = args.size
    grid = [
        [sample_height(args.seed, (px - n / 2) * args.step, (pz - n / 2) * args.step) for px in range(n + 1)]
        for pz in range(n + 1)
    ]

    buf = bytearray()
    for pz in range(n):
        buf.append(0)
        for px in range(n):
            h0, riv = grid[pz][px]
            dx = grid[pz][px + 1][0] - h0
            dz = grid[pz + 1][px][0] - h0
            shade = max(0.58, min(1.28, 0.96 + (-dx * 0.65 - dz * 0.55) / max(4.0, args.step * 1.6)))
            r, g, b = hypsometric_rgb(h0, riv, shade)
            buf.extend((r, g, b))

    write_png(args.out, n, n, bytes(buf))
    print(f"Rendered {n}x{n} terrain preview (seed={args.seed}, step={args.step}m) -> {args.out}")

    if args.stats:
        heights = [h for row in grid[:n] for h, _ in row[:n]]
        rivers = sum(1 for row in grid[:n] for _, r in row[:n] if r > 0.42)
        total = len(heights)
        share = lambda pred: 100.0 * sum(1 for h in heights if pred(h)) / total
        print(
            f"  land {share(lambda h: h >= SEA_LEVEL):.1f}% | "
            f"ocean {share(lambda h: h < SEA_LEVEL):.1f}% | "
            f"Y>=142 {share(lambda h: h >= 142):.2f}% | "
            f"Y>=178 {share(lambda h: h >= 178):.2f}% | "
            f"river {100.0 * rivers / total:.2f}% | "
            f"min {min(heights):.0f} max {max(heights):.0f}"
        )


if __name__ == "__main__":
    main()
