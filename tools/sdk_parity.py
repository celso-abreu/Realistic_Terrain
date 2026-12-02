#!/usr/bin/env python3
"""Checks `tools/sdk_stub.py` against a checkout of the pinned Horizon SDK.

The stub is what makes `cargo test --lib` and `cargo clippy` runnable without
the pinned SDK, and it is only useful while it keeps the shapes the real
`mod_api` has. This script compares the stub with the pinned source, item by
item, and reports the ones that drifted away.

Usage:

    python3 tools/sdk_parity.py --pin /path/to/horizon-checkout
    python3 tools/sdk_parity.py --pin . --strict     # exit 1 when something drifted

Point `--pin` at any checkout of the pinned build (`f1bb66f353cf…`). CI clones
it when it is reachable and runs this script; it does not run when the pin is
not reachable (see `docs/KNOWN-ISSUES.md` §1).

`Hooks::register_configs` / `config_loading` are deliberately **not** checked
here yet: the stub does not model them, so this script has nothing to diff
against (see `docs/KNOWN-ISSUES.md` §2b).

Each entry is (label, path in the pinned tree, needle that must appear there).
The needles are the exact declarations the mod compiles against, so a rename or
a signature change upstream turns into a red line here before it turns into a
confusing error inside `src/`.
"""

from __future__ import annotations

import argparse
import pathlib
import sys

# (area, file in the pinned tree, text that must be in the file, why the stub depends on it)
CHECKS: list[tuple[str, str, str]] = [
    (
        "hook macro",
        "docs/modding/src/start/writing-hooks.md",
        "#[mod_api::horizon_mod]",
    ),
    (
        "player_logged_in signature",
        "docs/modding/src/how-to/world/delayed-tasks.md",
        "fn player_logged_in(&self, host: &mut dyn ServerHost",
    ),
    (
        "SettingSpec + SettingsRegistrar",
        "crates/horizon-mod-vocab/src/content/mod_settings.rs",
        "pub fn range(",
    ),
    (
        "kept setting read (RegistrationContext::setting)",
        "crates/horizon-mod-vocab/src/world/phase.rs",
        "pub fn setting(",
    ),
    (
        "SettingSpec exports",
        "crates/horizon-mod-vocab/src/exports/mod_settings.rs",
        "SettingSpec",
    ),
    (
        "block_key",
        "crates/horizon-mod-vocab/src/parts/blocks.rs",
        "fn block_key(",
    ),
    (
        "player_tell",
        "crates/horizon-mod-vocab/src/host/players.rs",
        "fn player_tell(",
    ),
    (
        "Text::literal",
        "crates/horizon-mod-vocab/src/text/mod.rs",
        "pub fn literal(",
    ),
    (
        # `Registrar` is filled with one supertrait per part family at build time
        # (crates/horizon-mod-api-gen/src/parts.rs), which is why the stub can write
        # `pub trait Registrar: SettingsRegistrar` and `Hooks::register` can reach both.
        "Registrar union trait",
        "crates/horizon-mod-vocab/src/parts/unions.rs.in",
        "pub trait Registrar {}",
    ),
    (
        "setting_changed hook (owner-routed to the mod)",
        "crates/horizon-mod-vocab/src/hooks/setting_changed.rs",
        "owner = \"mod_id\"",
    ),
    (
        "DimensionSettings::sea_level (a mod generator reads none itself)",
        "crates/horizon-mod-vocab/src/world/dimension.rs",
        "pub sea_level: Option<i32>,",
    ),
    (
        "DimensionSettings::noise_settings (vanilla stages' source)",
        "crates/horizon-mod-vocab/src/world/dimension.rs",
        "pub noise_settings: String,",
    ),
    (
        "DensityFunction::fill (the node overrides it)",
        "crates/horizon-mod-vocab/src/world/density_function.rs",
        "fn fill(",
    ),
    (
        "DensityFunction::varies_with_y (default true)",
        "crates/horizon-mod-vocab/src/world/density_function.rs",
        "fn varies_with_y(&self) -> bool {",
    ),
    (
        "typed setting reads",
        "crates/horizon-mod-vocab/src/host/config.rs",
        "fn setting_f64(&self, key: &str) -> Option<f64>;",
    ),
]


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--pin", required=True, help="checkout of the pinned Horizon build")
    parser.add_argument(
        "--strict",
        action="store_true",
        help="exit 1 when a checked file is missing or has drifted",
    )
    args = parser.parse_args(argv)

    root = pathlib.Path(args.pin)
    if not (root / "crates").is_dir():
        print(f"error: {root} does not look like a Horizon checkout (no crates/)")
        return 2

    drifted: list[str] = []
    for area, relative, needle in CHECKS:
        path = root / relative
        if not path.is_file():
            drifted.append(f"{area}: {relative} is missing")
            continue
        if needle not in path.read_text(encoding="utf-8", errors="replace"):
            drifted.append(f"{area}: {relative} no longer mentions `{needle}`")

    if drifted:
        print(f"SDK drift: {len(drifted)} of {len(CHECKS)} checked shapes moved")
        for line in drifted:
            print(f"  - {line}")
        print("Update tools/sdk_stub.py and src/ to match the pinned tree, then re-run this.")
        return 1 if args.strict else 0

    print(f"OK: {len(CHECKS)} API shapes match the pinned tree")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
