#!/usr/bin/env bash
# Generate the Phase-0 probe mod for ONE case into probe/work/<case>/.
#
# Usage: probe/gen.sh <case>
#
# Copies exactly one file from upstream/ byte-for-byte (upstream/ is never
# modified), writes the manifest from the official content template, and
# prints a report: files copied, files skipped and why, sha256 verification.
set -euo pipefail

case_name="${1:?usage: probe/gen.sh <case>}"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
src_root="$repo_root/upstream"
work="$repo_root/probe/work/$case_name"

# case -> source file, relative to upstream/ (picked from the real 26.3 layout).
case "$case_name" in
  biome)
    src="data/terralith/worldgen/biome/alpha_islands.json" ;;
  noise)
    src="data/terralith/worldgen/noise/amethyst/calcite.json" ;;
  density_function)
    src="data/terralith/worldgen/density_function/overworld/arch/base.json" ;;
  noise_settings)
    src="data/terralith/worldgen/noise_settings/all_skylands.json" ;;
  configured_feature)
    # 26.3 renamed configured_feature to worldgen/feature/.
    src="data/terralith/worldgen/feature/alpha/clay_patch.json" ;;
  placed_feature)
    src="data/terralith/worldgen/placed_feature/alpha/clay_patch.json" ;;
  carver)
    src="data/terralith/worldgen/carver/deep_ravine.json" ;;
  structure)
    src="data/terralith/worldgen/structure/abandoned_camp/alpine_highlands.json" ;;
  template_pool)
    src="data/terralith/worldgen/template_pool/abandoned_camp/tent/birch_taiga.json" ;;
  processor_list)
    src="data/terralith/worldgen/processor_list/mage/ground.json" ;;
  structure_set)
    src="data/terralith/worldgen/structure_set/abandoned_camps.json" ;;
  material_rule)
    src="data/terralith/worldgen/material_rule/preliminary_surface.json" ;;
  multi_noise_biome_source_parameter_list)
    src="data/terralith/worldgen/multi_noise_biome_source_parameter_list/all_skylands.json" ;;
  world_preset)
    src="data/terralith/worldgen/world_preset/amplified_large_biomes.json" ;;
  dimension_type)
    src="data/terralith/dimension_type/amplified_large_biomes.json" ;;
  loot_table)
    src="data/terralith/loot_table/desert_outpost.json" ;;
  tags)
    src="data/terralith/tags/worldgen/structure/mage_towers.json" ;;
  predicate)
    src="data/terralith/predicate/terralith.json" ;;
  function)
    src="data/terralith/function/setup.mcfunction" ;;
  structure_nbt)
    src="data/terralith/structure/abandoned_camp/tent/alpine_highlands/3.nbt" ;;
  minecraft_overwrite)
    # Harmless cosmetic overwrite in the minecraft namespace (a wolf variant).
    src="data/minecraft/wolf_variant/ashen.json" ;;
  *)
    echo "error: unknown case '$case_name'" >&2
    exit 2 ;;
esac

src_path="$src_root/$src"
if [ ! -f "$src_path" ]; then
  echo "error: missing upstream file: $src_path" >&2
  echo "hint: upstream/ holds the extracted Terralith_26_3_port-minimo.zip and must be committed first." >&2
  exit 1
fi

rm -rf "$work"
mkdir -p "$work/$(dirname "$src")"
cp "$src_path" "$work/$src"

transformed=""
if [ "$case_name" = "multi_noise_biome_source_parameter_list" ]; then
  # Probe-only transformation: strip the two lithostitched:* extension keys so
  # the probe tests Horizon's own decoder for this registry, not Lithostitched's.
  # upstream/ is untouched; everything else in the file is kept.
  transformed="$(python3 - "$work/$src" <<'PY'
import json, sys
path = sys.argv[1]
with open(path, encoding="utf-8") as fh:
    data = json.load(fh)
removed = [key for key in list(data) if key.startswith("lithostitched:")]
for key in removed:
    del data[key]
with open(path, "w", encoding="utf-8", newline="\r\n") as fh:
    json.dump(data, fh, indent=2, ensure_ascii=False)
    fh.write("\n")
print("stripped keys: " + (", ".join(removed) if removed else "(none found)"))
PY
)"
fi

# Manifest fields from the official template:
# crates/cargo-horizon-mod/template/content/horizon-mod.toml (horizon-rust/horizon).
cat > "$work/horizon-mod.toml" <<'TOML'
id = "terralith"
name = "Terralith Probe"
version = "0.1.0"
description = "Phase-0 probe: one upstream file type at a time"
authors = []
api = "0.2"
side = "both"
capabilities = ["registries"]
TOML

echo "=== probe gen: $case_name ==="
echo "copied: upstream/$src -> probe/work/$case_name/$src"
if [ -n "$transformed" ]; then
  echo "transformed (probe only, upstream untouched): $transformed"
else
  src_sha="$(sha256sum "$src_path" | cut -d' ' -f1)"
  dst_sha="$(sha256sum "$work/$src" | cut -d' ' -f1)"
  if [ "$src_sha" = "$dst_sha" ]; then
    echo "sha256 match: $src_sha"
  else
    echo "error: byte mismatch after copy ($src_sha != $dst_sha)" >&2
    exit 1
  fi
fi
total_upstream="$(find "$src_root" -type f | wc -l | tr -d ' ')"
echo "skipped: $((total_upstream - 1)) upstream files (one-file probe by design; only this case's file is copied)"
echo "manifest: probe/work/$case_name/horizon-mod.toml (id=terralith, api=0.2, side=both, capabilities=[registries])"
echo "work tree:"
find "$work" -type f | sed "s|$repo_root/||" | sort | sed 's/^/  /'
