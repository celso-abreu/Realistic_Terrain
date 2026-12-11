#!/usr/bin/env python3
"""Port Terralith data from upstream/ into mod/, byte-for-byte.

Usage:
  python3 tools/port.py slice     # Fase 2: one complete biome + its features + tags
  python3 tools/port.py full      # Fase 3: every file a content mod may carry
  python3 tools/port.py --verify  # regenerate into a temp dir and byte-compare
                                  # with the committed mod/ (reads tools/port.mode)

Rules
- upstream/ is never modified; every copy is read as bytes and written as bytes,
  then re-read and compared (sha256), so CRLF/JSON/NBT bytes survive.
- mod/ is fully generated: horizon-mod.toml, icon.png, data/, assets/.
  Never edit mod/ by hand; change this script instead.
- Skipped files are reported with the reason.

Fence source (refusal captured in probe run 48795203064):
  "a mod adds files in its own namespaces (data/terralith/ and those listed in
   namespaces), to vanilla and convention (c) tags, to the villagers' work-block
   tags ..., or to vanilla's atlases"
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
UP = REPO / "upstream"
MOD = REPO / "mod"
MODE_FILE = REPO / "tools" / "port.mode"

SLICE_SEED = "data/terralith/worldgen/biome/alpha_islands.json"
SLICE_SEED_ID = "terralith:alpha_islands"

# 26.3 registry folders a plain `terralith:<path>` id can resolve into.
TYPE_DIRS = [
    "worldgen/biome",
    "worldgen/placed_feature",
    "worldgen/feature",
    "worldgen/carver",
    "worldgen/structure",
    "worldgen/template_pool",
    "worldgen/processor_list",
    "worldgen/structure_set",
    "worldgen/noise",
    "worldgen/density_function",
    "worldgen/noise_settings",
    "worldgen/material_rule",
    "worldgen/world_preset",
    "worldgen/multi_noise_biome_source_parameter_list",
    "worldgen/block_state_provider",
    "dimension_type",
    "loot_table",
    "predicate",
    "function",
]

# Official template fields (crates/cargo-horizon-mod/template/content/horizon-mod.toml)
# plus documented optional keys (docs/modding/src/reference/manifest.md).
MANIFEST = b"""id = "terralith"
name = "Terralith"
version = "2.6.5"
description = "Terralith 2.6.5 biomes, structures and worldgen data, ported from the Fabric datapack"
authors = ["Starmute", "catter1", "Apollo", "TheKingWhale"]
license = "MIT"
api = "0.2"
side = "both"
capabilities = ["registries"]
"""

REASON_FENCE_MINECRAFT = (
    "minecraft namespace fence: only data/minecraft/tags/ is allowed "
    "(refusal text captured in probe run 48795203064)"
)
REASON_FENCE_C = "convention namespace c: only data/c/tags/ is allowed by the fence"
REASON_OVERLAY = "option overlay (disable.*/enable.*): substitute decided in Fase 4"
REASON_ROOT = "not mod content (Fabric/pack metadata; pack.png is copied as icon.png)"


class Report:
    def __init__(self) -> None:
        self.copied: list[str] = []
        self.skipped: list[tuple[str, str]] = []  # (path, reason)
        self.unresolved: list[tuple[str, str]] = []  # (reference, referenced from)

    def skip_group(self, paths: list[Path], reason: str) -> None:
        for p in paths:
            self.skipped.append((str(p.relative_to(UP)), reason))


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def copy_bytes(src: Path, out_root: Path, rep: Report) -> None:
    data = src.read_bytes()
    dst = out_root / src.relative_to(UP)
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(data)
    if dst.read_bytes() != data:  # byte preservation, re-read and compared
        raise SystemExit(f"error: byte mismatch after copy: {src}")
    rep.copied.append(str(src.relative_to(UP)))


def write_generated(out_root: Path, rep: Report) -> None:
    """Manifest + icon: derived from upstream/pack.png and the official template."""
    (out_root / "horizon-mod.toml").write_bytes(MANIFEST)
    icon_src = UP / "pack.png"
    icon_data = icon_src.read_bytes()
    (out_root / "icon.png").write_bytes(icon_data)
    if (out_root / "icon.png").read_bytes() != icon_data:
        raise SystemExit("error: byte mismatch for icon.png")
    rep.copied.append("pack.png -> icon.png")
    rep.copied.append("horizon-mod.toml (generated from the official template fields)")


# --------------------------------------------------------------------------- full


def gen_full(out_root: Path, rep: Report) -> None:
    terralith_files = sorted(p for p in (UP / "data/terralith").rglob("*") if p.is_file())
    for p in terralith_files:
        copy_bytes(p, out_root, rep)

    mc = sorted(p for p in (UP / "data/minecraft").rglob("*") if p.is_file())
    mc_tags = [p for p in mc if "tags" in p.relative_to(UP / "data/minecraft").parts]
    for p in mc_tags:
        copy_bytes(p, out_root, rep)
    rep.skip_group([p for p in mc if p not in mc_tags], REASON_FENCE_MINECRAFT)

    c_files = sorted(p for p in (UP / "data/c").rglob("*") if p.is_file())
    c_tags = [p for p in c_files if "tags" in p.relative_to(UP / "data/c").parts]
    for p in c_tags:
        copy_bytes(p, out_root, rep)
    rep.skip_group([p for p in c_files if p not in c_tags], REASON_FENCE_C)

    lang = sorted(p for p in (UP / "assets/terralith/lang").glob("*.json") if p.is_file())
    for p in lang:
        copy_bytes(p, out_root, rep)

    overlays = sorted(
        p
        for d in list((UP).glob("disable.*")) + list((UP).glob("enable.*"))
        for p in d.rglob("*")
        if p.is_file()
    )
    rep.skip_group(overlays, REASON_OVERLAY)

    roots = [
        UP / "PORTING_NOTES.md",
        UP / "fabric.mod.json",
        UP / "pack.mcmeta",
    ]
    rep.skip_group([p for p in roots if p.exists()], REASON_ROOT)

    write_generated(out_root, rep)


# -------------------------------------------------------------------------- slice


def iter_refs(node, is_tag_file: bool):
    """Yield (reference, force_tag) strings from a parsed JSON document.

    Tag files only follow nested `#terralith:` tags: their plain values are
    ids of other things (biomes, structures...) and following those would
    swallow the whole mod.
    """
    if isinstance(node, dict):
        for value in node.values():
            yield from iter_refs(value, is_tag_file)
    elif isinstance(node, list):
        for value in node:
            yield from iter_refs(value, is_tag_file)
    elif isinstance(node, str):
        if node.startswith("#terralith:"):
            yield node[1:], True
        elif node.startswith("terralith:") and not is_tag_file:
            yield node, False


def resolve(ref: str, force_tag: bool) -> list[Path]:
    """Map a terralith id to existing upstream files (may be several).

    A plain id can be a registry file, an NBT structure, or a block/worldgen
    tag (predicates such as `tag_match` name tags without `#`), so every store
    is searched unless the id is already known to be a tag.
    """
    path = ref.split(":", 1)[1]
    found: list[Path] = []
    if not force_tag:
        for d in TYPE_DIRS:
            p = UP / "data/terralith" / d / (path + ".json")
            if p.is_file():
                found.append(p)
        nbt = UP / "data/terralith/structure" / (path + ".nbt")
        if nbt.is_file():
            found.append(nbt)
    tags_root = UP / "data/terralith/tags"
    suffix = path + ".json"
    for p in tags_root.rglob("*.json"):
        rel = str(p.relative_to(tags_root))
        if rel == suffix or rel.endswith("/" + suffix):
            found.append(p)
    return found


def gen_slice(out_root: Path, rep: Report) -> None:
    seed = UP / SLICE_SEED
    if not seed.is_file():
        raise SystemExit(f"error: missing slice seed {seed}")
    seen: set[Path] = set()
    queue: list[Path] = [seed]
    # Tags that cite the seed biome are part of "the biome with its tags".
    tags_root = UP / "data/terralith/tags"
    seed_bytes = SLICE_SEED_ID.encode()
    for t in sorted(tags_root.rglob("*.json")):
        if seed_bytes in t.read_bytes():
            queue.append(t)

    while queue:
        f = queue.pop()
        if f in seen:
            continue
        seen.add(f)
        copy_bytes(f, out_root, rep)
        if f.suffix != ".json":
            continue
        is_tag_file = "tags" in f.relative_to(UP / "data/terralith").parts
        try:
            doc = json.loads(f.read_bytes())
        except ValueError as exc:
            rep.unresolved.append((f"unparsable: {exc}", str(f.relative_to(UP))))
            continue
        for ref, force_tag in iter_refs(doc, is_tag_file):
            cands = resolve(ref, force_tag)
            if not cands:
                rep.unresolved.append((ref, str(f.relative_to(UP))))
            for c in cands:
                if c not in seen:
                    queue.append(c)

    write_generated(out_root, rep)


# --------------------------------------------------------------- verify and main


def generate(mode: str, out_root: Path) -> Report:
    rep = Report()
    if mode == "full":
        gen_full(out_root, rep)
    elif mode == "slice":
        gen_slice(out_root, rep)
    else:
        raise SystemExit(f"error: unknown mode {mode!r}")
    return rep


def print_report(rep: Report, mode: str) -> None:
    by_top: dict[str, int] = {}
    for path in rep.copied:
        top = path.split("/")[0]
        by_top[top] = by_top.get(top, 0) + 1
    print(f"=== port report (mode={mode}) ===")
    print(f"copied: {len(rep.copied)} files")
    for top, count in sorted(by_top.items()):
        print(f"  {top}: {count}")
    skip_reasons: dict[str, int] = {}
    for _path, reason in rep.skipped:
        skip_reasons[reason] = skip_reasons.get(reason, 0) + 1
    print(f"skipped: {len(rep.skipped)} files")
    for reason, count in sorted(skip_reasons.items()):
        print(f"  [{count}] {reason}")
    if rep.unresolved:
        print(f"unresolved references: {len(rep.unresolved)}")
        for ref, src in rep.unresolved[:20]:
            print(f"  {ref}  (from {src})")
        if len(rep.unresolved) > 20:
            print(f"  ... and {len(rep.unresolved) - 20} more")


def verify() -> int:
    if not MODE_FILE.is_file():
        print("error: tools/port.mode missing; run a generation first", file=sys.stderr)
        return 1
    mode = MODE_FILE.read_text().strip()
    with tempfile.TemporaryDirectory() as tmp:
        generate(mode, Path(tmp))
        tmp_root = Path(tmp)
        tmp_files = {p.relative_to(tmp_root) for p in tmp_root.rglob("*") if p.is_file()}
        mod_files = {p.relative_to(MOD) for p in MOD.rglob("*") if p.is_file()}
        problems: list[str] = []
        for rel in sorted(tmp_files - mod_files):
            problems.append(f"missing in mod/: {rel}")
        for rel in sorted(mod_files - tmp_files):
            problems.append(f"extra in mod/: {rel}")
        for rel in sorted(tmp_files & mod_files):
            a = (tmp_root / rel).read_bytes()
            b = (MOD / rel).read_bytes()
            if a != b:
                problems.append(
                    f"content differs: {rel} (regen {sha256(a)[:12]} vs mod {sha256(b)[:12]})"
                )
        if problems:
            print(f"verify FAILED ({len(problems)} problems):", file=sys.stderr)
            for p in problems[:50]:
                print(f"  {p}", file=sys.stderr)
            return 1
        print(f"verify OK: {len(tmp_files)} files byte-identical to a fresh '{mode}' generation")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", nargs="?", choices=["slice", "full"])
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()

    if args.verify:
        return verify()
    if not args.mode:
        parser.error("a mode (slice|full) is required unless --verify")
    if not UP.is_dir():
        print("error: upstream/ is missing (extract the zip first)", file=sys.stderr)
        return 1

    rep = generate(args.mode, MOD)
    MODE_FILE.write_text(args.mode + "\n")
    print_report(rep, args.mode)
    total = sum(1 for p in MOD.rglob("*") if p.is_file())
    print(f"mod/ now holds {total} files (mode written to tools/port.mode)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
