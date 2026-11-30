#!/usr/bin/env python3
"""Builds the static GitHub Pages download portal (`docs/` or `_site/`) for Realistic Terrain."""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent.parent
DOCS_SRC = ROOT / "docs"
REPO_SLUG = "celso-abreu/Realistic_Terrain"


def parse_toml_str(text: str, key: str) -> str:
    m = re.search(rf'^{re.escape(key)}\s*=\s*"([^"]+)"', text, re.M)
    if not m:
        raise ValueError(f"Missing {key} in TOML")
    return m.group(1)


def git_head_short() -> str:
    try:
        out = subprocess.check_output(
            ["git", "rev-parse", "--short=7", "HEAD"],
            cwd=ROOT,
            stderr=subprocess.DEVNULL,
            text=True,
        ).strip()
        return out or "main"
    except Exception:
        return "main"


def build_metadata(hmod_path: Path | None, include_timestamp: bool) -> dict:
    """Builds the metadata `docs/app.js` reads.

    `include_timestamp` is False for the committed (`docs/`) copy so that
    `--sync-docs` is reproducible: no git SHA and no wall-clock timestamp, which
    would otherwise make every run dirty the working tree.
    """
    cargo_txt = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    hmod_txt = (ROOT / "horizon-mod.toml").read_text(encoding="utf-8")

    version = parse_toml_str(cargo_txt, "version")
    mod_id = parse_toml_str(hmod_txt, "id")
    name = parse_toml_str(hmod_txt, "name")
    sdk_commit = parse_toml_str(hmod_txt, "horizon")

    tag = f"v{version}"
    hmod_filename = f"{mod_id}.hmod"
    has_bundled = hmod_path is not None and hmod_path.is_file()
    size_bytes: int | None = None
    sha256_hex: str | None = None

    if has_bundled and hmod_path is not None:
        raw = hmod_path.read_bytes()
        size_bytes = len(raw)
        sha256_hex = hashlib.sha256(raw).hexdigest()

    return {
        "mod_id": mod_id,
        "name": name,
        "version": version,
        "tag": tag,
        "repo": REPO_SLUG,
        "sdk_commit": sdk_commit,
        "sdk_short": sdk_commit[:7],
        "minecraft_target": "Java Edition 26.3 (Horizon Native)",
        "git_sha": git_head_short() if include_timestamp else None,
        "built_at_utc": (
            datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
            if include_timestamp
            else None
        ),
        "hmod_filename": hmod_filename,
        "has_bundled_hmod": has_bundled,
        "bundled_download_url": (
            f"./downloads/{hmod_filename}?v={sha256_hex[:12]}"
            if has_bundled and sha256_hex
            else (f"./downloads/{hmod_filename}" if has_bundled else None)
        ),
        "bundled_versioned_url": (
            f"./downloads/{mod_id}-{tag}.hmod" if has_bundled else None
        ),
        "release_latest_url": f"https://github.com/{REPO_SLUG}/releases/latest/download/{hmod_filename}",
        "release_tagged_url": f"https://github.com/{REPO_SLUG}/releases/download/{tag}/{hmod_filename}",
        "releases_page_url": f"https://github.com/{REPO_SLUG}/releases",
        "repo_url": f"https://github.com/{REPO_SLUG}",
        "hmod_size_bytes": size_bytes,
        "hmod_sha256": sha256_hex,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=DOCS_SRC)
    parser.add_argument("--hmod", type=Path, default=None)
    parser.add_argument("--sync-docs", action="store_true")
    args = parser.parse_args()

    out_dir: Path = DOCS_SRC if args.sync_docs else args.out
    if out_dir.resolve() != DOCS_SRC.resolve():
        if out_dir.exists():
            shutil.rmtree(out_dir)
        shutil.copytree(DOCS_SRC, out_dir)

    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / ".nojekyll").write_text("", encoding="utf-8")
    assets_dir = out_dir / "assets"
    assets_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "icon.png", assets_dir / "icon.png")
    (assets_dir / "icon.png").chmod(0o644)

    meta = build_metadata(args.hmod, include_timestamp=not args.sync_docs)

    if args.hmod is not None and args.hmod.is_file():
        dl_dir = out_dir / "downloads"
        dl_dir.mkdir(parents=True, exist_ok=True)
        hmod_name = str(meta["hmod_filename"])
        tag = str(meta["tag"])
        dest_main = dl_dir / hmod_name
        dest_ver = dl_dir / f"{meta['mod_id']}-{tag}.hmod"
        shutil.copy2(args.hmod, dest_main)
        shutil.copy2(args.hmod, dest_ver)
        dest_main.chmod(0o644)
        dest_ver.chmod(0o644)
        sha256_hex = str(meta["hmod_sha256"])
        (dl_dir / f"{hmod_name}.sha256").write_text(
            f"{sha256_hex}  {hmod_name}\n", encoding="utf-8"
        )

    (out_dir / "build-info.json").write_text(
        json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"Built Pages site in {out_dir} -> {meta['name']} {meta['tag']}")


if __name__ == "__main__":
    main()
