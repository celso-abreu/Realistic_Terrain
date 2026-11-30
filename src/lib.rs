//! `Realistic Terrain` — Horizon Native Mod entry point.

#![deny(unsafe_code)]

pub mod biome_map;
pub mod constants;
pub mod generator;
pub mod hydrology;
pub mod noise;
pub mod settings;
pub mod spline;
#[cfg(test)]
mod tests;

use crate::constants::{
    BIOME_SOURCE_FULL_ID, BIOME_SOURCE_ID, DENSITY_FN_ID, DIMENSION_ID, GENERATOR_FULL_ID,
    GENERATOR_ID, OVERWORLD_REGION_ID, WORLD_HEIGHT, WORLD_MIN_Y,
};
use crate::generator::{
    ContinentalBiomeSource, RealisticChunkGenerator, TectonicReliefDensityType,
};
use mod_api::{
    BiomePoint, BiomeRegion, ClientHost, DimensionSettings, Hooks, PlayerLoggedInEvent, Registrar,
    RegistrationContext, ServerHost, SettingRegistry, SettingValue, Text,
};

#[derive(Default)]
pub struct RealisticTerrainMod;

fn surface_biome_point(
    biome: &str,
    temperature: (f32, f32),
    humidity: (f32, f32),
    continentalness: (f32, f32),
    erosion: (f32, f32),
) -> BiomePoint {
    BiomePoint {
        biome: biome.into(),
        temperature,
        humidity,
        continentalness,
        erosion,
        depth: (0.0, 0.0),
        weirdness: (-1.0, 1.0),
        offset: 0.0,
    }
}

fn cordillera_overworld_region() -> BiomeRegion {
    let all = (-1.0, 1.0);
    let cold = (-1.0, -0.15);
    let temperate = (-0.15, 1.0);
    let inland = (-0.11, 1.0);

    BiomeRegion {
        dimension: "minecraft:overworld".into(),
        weight: 6,
        points: vec![
            surface_biome_point("minecraft:deep_cold_ocean", cold, all, (-1.05, -0.42), all),
            surface_biome_point("minecraft:ocean", all, all, (-0.42, -0.18), all),
            surface_biome_point(
                "minecraft:stony_shore",
                all,
                all,
                (-0.18, -0.11),
                (-1.0, -0.1),
            ),
            surface_biome_point("minecraft:beach", all, all, (-0.18, -0.11), (-0.1, 1.0)),
            surface_biome_point("minecraft:jagged_peaks", cold, all, inland, (-1.0, -0.68)),
            surface_biome_point(
                "minecraft:stony_peaks",
                temperate,
                all,
                inland,
                (-1.0, -0.68),
            ),
            surface_biome_point("minecraft:grove", cold, all, inland, (-0.68, -0.32)),
            surface_biome_point("minecraft:meadow", temperate, all, inland, (-0.68, -0.32)),
            surface_biome_point(
                "minecraft:old_growth_pine_taiga",
                cold,
                all,
                inland,
                (-0.32, 1.0),
            ),
            surface_biome_point(
                "minecraft:forest",
                temperate,
                (0.0, 1.0),
                inland,
                (-0.32, 1.0),
            ),
            surface_biome_point(
                "minecraft:plains",
                temperate,
                (-1.0, 0.0),
                inland,
                (-0.32, 1.0),
            ),
        ],
    }
}

#[mod_api::horizon_mod]
impl Hooks for RealisticTerrainMod {
    fn register(&self, registrar: &mut dyn Registrar, _ctx: &RegistrationContext) {
        let bedrock = registrar.block_key("minecraft:bedrock");
        let deepslate = registrar.block_key("minecraft:deepslate");
        let stone = registrar.block_key("minecraft:stone");
        let water = registrar.block_key("minecraft:water");

        registrar.register_chunk_generator(
            GENERATOR_ID,
            RealisticChunkGenerator {
                bedrock,
                deepslate,
                stone,
                water,
            },
        );
        registrar.register_biome_source(BIOME_SOURCE_ID, ContinentalBiomeSource);
        registrar.register_density_function_type(DENSITY_FN_ID, TectonicReliefDensityType);

        registrar.register_dimension(
            DIMENSION_ID,
            DimensionSettings {
                min_y: WORLD_MIN_Y,
                height: WORLD_HEIGHT,
                logical_height: WORLD_HEIGHT,
                generator: GENERATOR_FULL_ID.into(),
                mod_biome_source: Some(BIOME_SOURCE_FULL_ID.into()),
            },
        );

        let _ = registrar.declare_biome_region(OVERWORLD_REGION_ID, cordillera_overworld_region());
    }

    fn settings(&self, registry: &mut dyn SettingRegistry) {
        settings::register_all(registry);
    }

    fn on_setting_changed(&self, _host: &mut dyn ClientHost, key: &str, value: SettingValue) {
        settings::apply_setting(key, value);
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if !settings::log_summary_enabled() {
            return;
        }
        if let Some(player) = host.player(event.player) {
            let p = settings::current_params();
            let msg = format!(
                "[Realistic Terrain] Active (scale {:.0}m, relief {:.0}%, dimension `{}`)",
                p.continent_wavelength,
                p.relief_scale * 100.0,
                GENERATOR_FULL_ID,
            );
            let _ = player.tell(host, Text::literal(msg));
        }
    }
}
