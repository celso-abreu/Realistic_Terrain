#!/usr/bin/env python3
"""Zero-dependency integrity & Horizon Native Mod layout verifier for Realistic Terrain."""

from __future__ import annotations

import json
import os
from pathlib import Path
import re
import struct
import zlib

ROOT = Path(__file__).resolve().parent.parent
MOD_ID = "realistic_terrain"
NOT_PACKAGED = {".git", "target", ".horizon", "_site", ".venv", "__pycache__"}


def parse_rgba8_png_info(path: Path) -> tuple[int, int, set[int]]:
    raw = path.read_bytes()
    assert raw[:8] == b"\x89PNG\r\n\x1a\n", f"{path}: invalid PNG header"
    pos = 8
    width = height = 0
    idat = bytearray()
    while pos < len(raw):
        length = struct.unpack(">I", raw[pos : pos + 4])[0]
        ctype = raw[pos + 4 : pos + 8]
        chunk = raw[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if ctype == b"IHDR":
            width, height, bit_depth, color_type, *_ = struct.unpack(">IIBBBBB", chunk)
            assert bit_depth == 8 and color_type == 6, f"{path}: expected 8-bit RGBA PNG"
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break

    decompressed = zlib.decompress(bytes(idat))
    stride = width * 4
    alphas: set[int] = set()
    prev = bytearray(stride)
    offset = 0
    for _ in range(height):
        ftype = decompressed[offset]
        row = bytearray(decompressed[offset + 1 : offset + 1 + stride])
        offset += 1 + stride
        if ftype == 1:
            for i in range(4, stride):
                row[i] = (row[i] + row[i - 4]) & 0xFF
        elif ftype == 2:
            for i in range(stride):
                row[i] = (row[i] + prev[i]) & 0xFF
        elif ftype != 0:
            raise AssertionError(f"{path}: unsupported PNG filter {ftype}")
        for x in range(width):
            alphas.add(row[x * 4 + 3])
        prev = row
    return width, height, alphas


def verify_native_package_tree(root: Path) -> None:
    assert not (root / "build.rs").exists(), "E_NATIVE_BUILD_SCRIPT: Native mods must not contain build.rs"
    for p in root.rglob("*"):
        rel_parts = p.relative_to(root).parts
        if any(part in NOT_PACKAGED for part in rel_parts):
            continue
        if p.is_file():
            rel = p.relative_to(root).as_posix()
            if rel.startswith(("assets/", "data/")):
                continue
            is_allowed_source = (
                rel in {"Cargo.toml", "Cargo.lock"}
                or (rel.startswith("src/") and (rel.endswith(".rs") or rel.endswith(".toml")))
                or ("/" not in rel and rel.startswith(("README", "LICENSE", "LICENCE", "COPYING", "NOTICE")))
            )
            if not is_allowed_source and (
                rel.endswith(".rs") or (rel.endswith(".toml") and rel != "horizon-mod.toml")
            ):
                raise AssertionError(
                    f"Horizon manifest.rs rejects `{rel}` (`unexpected package path`)! "
                    "Keep all .rs inside src/ and .toml configs inside Cargo.toml."
                )
            if is_allowed_source and os.name == "posix":
                mode = p.stat().st_mode
                assert (mode & 0o111) == 0, f"{rel}: packaged source file must not have +x executable bit"
                assert (mode & 0o022) == 0, f"{rel}: packaged source file must be 0644 (writable only by its owner)"


def verify_repo_tree_is_packed_verbatim(root: Path) -> None:
    """`.git`, `target/`, `.horizon/` and `_site/` are the only unpublishable roots.

    Everything else this repository commits is either packaged by the Horizon
    native packer or served by GitHub Pages, so keep that set small and known.
    """
    allowed_roots = {
        ".github",
        ".gitignore",
        "Cargo.toml",
        "CHANGELOG.md",
        "LICENSE",
        "README.md",
        "assets",
        "data",
        "docs",
        "examples",
        "horizon-mod.toml",
        "icon.png",
        "src",
        "tools",
    }
    present = {p.name for p in root.iterdir() if p.name not in NOT_PACKAGED}
    unexpected = sorted(present - allowed_roots)
    assert not unexpected, f"Unexpected repository root entries: {unexpected}"


def verify_readme_layout(root: Path, readme_txt: str) -> None:
    """The README's layout tree and the repository must not drift.

    The per-file checks in `main` compare `src/` and `tools/`; this one covers
    the folder list, so a renamed or added top-level folder cannot be forgotten.
    """
    listed_dirs = {
        line.split("/")[0]
        for line in re.findall(
            r"^(\.[A-Za-z0-9_-]+|[A-Za-z0-9_-]+)/[A-Za-z0-9_./-]*\s*(?:#.*)?$",
            readme_txt,
            re.M,
        )
    }
    on_disk_dirs = {
        p.name for p in root.iterdir() if p.is_dir() and p.name not in NOT_PACKAGED
    }
    assert listed_dirs == on_disk_dirs, (
        "README layout tree drift: "
        f"listed {sorted(listed_dirs)} vs on disk {sorted(on_disk_dirs)}"
    )


def main() -> None:
    verify_native_package_tree(ROOT)
    verify_repo_tree_is_packed_verbatim(ROOT)
    verify_readme_layout(ROOT, (ROOT / "README.md").read_text(encoding="utf-8"))

    cargo_txt = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    hmod_txt = (ROOT / "horizon-mod.toml").read_text(encoding="utf-8")
    readme_txt = (ROOT / "README.md").read_text(encoding="utf-8")
    changelog_txt = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    assert (ROOT / "LICENSE").is_file(), "Missing LICENSE file"

    assert "[package.metadata.horizon]" not in cargo_txt, (
        "Native mods pin Horizon in horizon-mod.toml [native], never [package.metadata.horizon]"
    )
    assert "[features]" not in cargo_txt, "E_NATIVE_FEATURES: Native mods must not declare [features]"
    assert 'horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }' in cargo_txt
    # A native mod is one crate in the launcher's shared workspace: declaring its
    # own `[workspace]` is refused by the builder and breaks `cargo horizon-mod`.
    assert "[workspace]" not in cargo_txt, "E_NATIVE_WORKSPACE: drop [workspace]; a mod is one crate"

    cargo_ver = re.search(r'^version\s*=\s*"([^"]+)"', cargo_txt, re.M)
    hmod_ver = re.search(r'^version\s*=\s*"([^"]+)"', hmod_txt, re.M)
    hmod_id = re.search(r'^id\s*=\s*"([^"]+)"', hmod_txt, re.M)
    horizon_pin = re.search(r'^horizon\s*=\s*"([0-9a-f]{40})"', hmod_txt, re.M)
    mixins_pin = re.search(r'^mixins\s*=\s*"([0-9a-f]{40})"', hmod_txt, re.M)
    game_pin = re.search(r'^game\s*=\s*"([^"]+)"', hmod_txt, re.M)

    assert cargo_ver and hmod_ver and cargo_ver.group(1) == hmod_ver.group(1), "Version mismatch"
    ver = cargo_ver.group(1)
    assert hmod_id and hmod_id.group(1) == MOD_ID, f"Expected id = {MOD_ID}"
    assert horizon_pin and mixins_pin and game_pin and game_pin.group(1) == "26.3", (
        "Missing or invalid [native] game / horizon / mixins 40-hex pins in horizon-mod.toml"
    )
    assert f"v{ver}" in readme_txt and f"## `v{ver}`" in changelog_txt

    sdk_sha = horizon_pin.group(1)
    # Every workflow that builds the native package pins the same SDK build.
    for wf_name in ("ci.yml", "release.yml"):
        wf_txt = (ROOT / ".github" / "workflows" / wf_name).read_text(encoding="utf-8")
        wf_pin = re.search(r"HORIZON_SDK_COMMIT:\s*([0-9a-f]{40})", wf_txt)
        assert wf_pin and wf_pin.group(1) == sdk_sha, f"{wf_name} HORIZON_SDK_COMMIT mismatch"
    # The Pages workflow never builds native code: it publishes `docs/`.
    pages_txt = (ROOT / ".github" / "workflows" / "pages.yml").read_text(encoding="utf-8")
    assert "cargo horizon-mod" not in pages_txt, (
        "pages.yml must not build the native package: a `.hmod` ships as a Release asset"
    )
    assert "continue-on-error: true" in pages_txt, (
        "pages.yml must degrade to a Settings hint when the token cannot create the site"
    )
    assert "tools/build_pages.py" in pages_txt, "pages.yml must assemble the portal"

    for rs_path in (ROOT / "src").glob("*.rs"):
        rs_txt = rs_path.read_text(encoding="utf-8")
        assert "forbid(unsafe_code)" not in rs_txt, (
            f"{rs_path.name}: use deny(unsafe_code), never forbid(unsafe_code) in Horizon native mods"
        )

    disk_rs = {p.name for p in (ROOT / "src").glob("*.rs")}
    readme_rs = set(re.findall(r"^\s+([a-z0-9_]+\.rs)\b", readme_txt, re.M))
    assert disk_rs == readme_rs, f"README src/*.rs drift: {sorted(disk_rs)} vs {sorted(readme_rs)}"

    disk_py = {p.name for p in (ROOT / "tools").glob("*.py")}
    readme_py = set(re.findall(r"^\s+([a-z0-9_]+\.py)\b", readme_txt, re.M))
    assert disk_py == readme_py, f"README tools/*.py drift: {sorted(disk_py)} vs {sorted(readme_py)}"

    json_files = sorted(
        list((ROOT / "assets").rglob("*.json")) + list((ROOT / "data").rglob("*.json"))
    )
    assert json_files, "Expected JSON files in assets/ and data/"
    for jf in json_files:
        json.loads(jf.read_text(encoding="utf-8"))

    lang_dir = ROOT / "assets" / MOD_ID / "lang"
    en = json.loads((lang_dir / "en_us.json").read_text(encoding="utf-8"))
    for lf in sorted(lang_dir.glob("*.json")):
        d = json.loads(lf.read_text(encoding="utf-8"))
        assert set(d.keys()) == set(en.keys()), f"{lf.name} key mismatch vs en_us.json"

    settings_rs = (ROOT / "src" / "settings.rs").read_text(encoding="utf-8")
    for _, key_val in re.findall(
        r'pub const\s+(KEY_[A-Z0-9_]+)\s*:\s*&str\s*=\s*"([^"]+)"', settings_rs
    ):
        assert f"config.{MOD_ID}.{key_val}" in en, f"Missing lang key config.{MOD_ID}.{key_val}"
        assert f"config.{MOD_ID}.{key_val}.tooltip" in en

    for note in ("WORKLOG.md", "KNOWN-ISSUES.md"):
        assert note in readme_txt, (
            f"README must point at docs/{note}: the maintainer notes are part of the deliverable"
        )
        assert (ROOT / "docs" / note).is_file(), f"docs/{note} is missing"

    build_info = json.loads((ROOT / "docs" / "build-info.json").read_text(encoding="utf-8"))
    assert build_info.get("version") == ver and build_info.get("sdk_commit") == sdk_sha
    index_html = (ROOT / "docs" / "index.html").read_text(encoding="utf-8")
    assert f"v{ver}" in index_html, "docs/index.html badge version drift"

    icon_path = ROOT / "icon.png"
    assert icon_path.is_file() and 0 < icon_path.stat().st_size <= 262_144
    iw, ih, alphas = parse_rgba8_png_info(icon_path)
    assert iw == ih and 1 <= iw <= 512 and alphas <= {0, 255}

    print(
        f"OK: {MOD_ID} v{ver} [native game=26.3 horizon={sdk_sha[:7]}], "
        f"{len(disk_rs)} Rust modules, {len(json_files)} JSONs, {len(en)} lang keys, icon {iw}x{ih} verified."
    )


if __name__ == "__main__":
    main()
