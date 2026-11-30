//! Mod settings registered in `Options > Mods > Realistic Terrain > Config`
//! with lock-free atomic reads safe for parallel worldgen worker threads.

use crate::constants::{
    DEFAULT_CONTINENT_WAVELENGTH, DEFAULT_EROSE_STRENGTH, DEFAULT_RELIEF_SCALE,
    DEFAULT_RIDGE_SHARPNESS, DEFAULT_RIVER_WIDTH,
};
use mod_api::{SettingRegistry, SettingValue, SliderSetting, ToggleSetting};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const KEY_CONTINENT_SCALE: &str = "continent_scale";
pub const KEY_RELIEF_SCALE: &str = "relief_scale";
pub const KEY_RIDGE_SHARPNESS: &str = "ridge_sharpness";
pub const KEY_RIVER_WIDTH: &str = "river_width";
pub const KEY_VALLEY_CARVING: &str = "valley_carving";
pub const KEY_LOG_WORLDGEN_SUMMARY: &str = "log_worldgen_summary";

static CONTINENT_SCALE_PCT: AtomicU32 = AtomicU32::new(100);
static RELIEF_SCALE_PCT: AtomicU32 = AtomicU32::new(100);
static RIDGE_SHARPNESS_PCT: AtomicU32 = AtomicU32::new(135);
static RIVER_WIDTH_PCT: AtomicU32 = AtomicU32::new(100);
static VALLEY_CARVING_PCT: AtomicU32 = AtomicU32::new(100);
static LOG_SUMMARY: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, Debug)]
pub struct TerrainParams {
    pub continent_wavelength: f64,
    pub continent_scale_factor: f64,
    pub relief_scale: f64,
    pub ridge_sharpness: f64,
    pub river_width: f64,
    pub valley_carving: f64,
}

impl Default for TerrainParams {
    fn default() -> Self {
        Self {
            continent_wavelength: DEFAULT_CONTINENT_WAVELENGTH,
            continent_scale_factor: 1.0,
            relief_scale: DEFAULT_RELIEF_SCALE,
            ridge_sharpness: DEFAULT_RIDGE_SHARPNESS,
            river_width: DEFAULT_RIVER_WIDTH,
            valley_carving: DEFAULT_EROSE_STRENGTH,
        }
    }
}

#[inline]
pub fn current_params() -> TerrainParams {
    let cont_factor = (CONTINENT_SCALE_PCT.load(Ordering::Relaxed) as f64 / 100.0).clamp(0.4, 2.5);
    TerrainParams {
        continent_wavelength: DEFAULT_CONTINENT_WAVELENGTH * cont_factor,
        continent_scale_factor: cont_factor,
        relief_scale: (RELIEF_SCALE_PCT.load(Ordering::Relaxed) as f64 / 100.0).clamp(0.4, 2.2),
        ridge_sharpness: (RIDGE_SHARPNESS_PCT.load(Ordering::Relaxed) as f64 / 100.0)
            .clamp(0.8, 2.5),
        river_width: (RIVER_WIDTH_PCT.load(Ordering::Relaxed) as f64 / 100.0).clamp(0.4, 2.2),
        valley_carving: (VALLEY_CARVING_PCT.load(Ordering::Relaxed) as f64 / 100.0).clamp(0.3, 1.5),
    }
}

#[inline]
pub fn log_summary_enabled() -> bool {
    LOG_SUMMARY.load(Ordering::Relaxed)
}

pub fn register_all(registry: &mut dyn SettingRegistry) {
    let sliders: [(&str, f64, f64, f64); 5] = [
        (KEY_CONTINENT_SCALE, 50.0, 220.0, 100.0),
        (KEY_RELIEF_SCALE, 50.0, 180.0, 100.0),
        (KEY_RIDGE_SHARPNESS, 90.0, 220.0, 135.0),
        (KEY_RIVER_WIDTH, 50.0, 200.0, 100.0),
        (KEY_VALLEY_CARVING, 40.0, 140.0, 100.0),
    ];
    for (key, min, max, default) in sliders {
        let mut s = SliderSetting::new(
            key,
            format!("config.realistic_terrain.{key}"),
            min,
            max,
            5.0,
            default,
        );
        s.tooltip = Some(format!("config.realistic_terrain.{key}.tooltip"));
        let v = registry.add_slider(s);
        apply_setting(key, SettingValue::Float(v));
    }

    let mut toggle = ToggleSetting::new(
        KEY_LOG_WORLDGEN_SUMMARY,
        format!("config.realistic_terrain.{KEY_LOG_WORLDGEN_SUMMARY}"),
        true,
    );
    toggle.tooltip = Some(format!(
        "config.realistic_terrain.{KEY_LOG_WORLDGEN_SUMMARY}.tooltip"
    ));
    let enabled = registry.add_toggle(toggle);
    apply_setting(KEY_LOG_WORLDGEN_SUMMARY, SettingValue::Bool(enabled));
}

pub fn apply_setting(key: &str, value: SettingValue) {
    match (key, value) {
        (KEY_CONTINENT_SCALE, SettingValue::Float(v)) => {
            CONTINENT_SCALE_PCT.store(v.round().clamp(40.0, 250.0) as u32, Ordering::Relaxed);
        }
        (KEY_RELIEF_SCALE, SettingValue::Float(v)) => {
            RELIEF_SCALE_PCT.store(v.round().clamp(40.0, 220.0) as u32, Ordering::Relaxed);
        }
        (KEY_RIDGE_SHARPNESS, SettingValue::Float(v)) => {
            RIDGE_SHARPNESS_PCT.store(v.round().clamp(80.0, 250.0) as u32, Ordering::Relaxed);
        }
        (KEY_RIVER_WIDTH, SettingValue::Float(v)) => {
            RIVER_WIDTH_PCT.store(v.round().clamp(40.0, 220.0) as u32, Ordering::Relaxed);
        }
        (KEY_VALLEY_CARVING, SettingValue::Float(v)) => {
            VALLEY_CARVING_PCT.store(v.round().clamp(30.0, 150.0) as u32, Ordering::Relaxed);
        }
        (KEY_LOG_WORLDGEN_SUMMARY, SettingValue::Bool(b)) => {
            LOG_SUMMARY.store(b, Ordering::Relaxed);
        }
        _ => {}
    }
}
