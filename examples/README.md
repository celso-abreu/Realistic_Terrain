# Examples — Previewing Terrain & Testing In-Game

## 1. Offline Shaded Relief PNG Preview (`tools/preview_terrain.py`)

Preview a `3072 × 3072`-block region (`12 blocks/pixel` at `256 × 256` resolution) with shaded hypsometric coloring, coastline contours, and carved river channels in under 1 second without launching the game:

```sh
python3 tools/preview_terrain.py --seed 2026 --size 256 --step 12 --out target/preview_2026.png
```

## 2. Exploring the Custom Native Dimension In-Game

Once built into your Horizon Launcher instance (`horizon-launcher native-build . --instance "My Instance" --trust-native-code`):

1. Create a new world — the **Overworld** automatically includes the `realistic_terrain:cordillera` biome region;
2. Or teleport directly into the full custom `ChunkGenerator` dimension:
   ```mcfunction
   /execute in realistic_terrain:frontier run tp @s 0 160 0
   ```
