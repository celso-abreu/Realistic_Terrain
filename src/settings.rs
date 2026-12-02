//! Mod settings, declared through the real Horizon mod API.
//!
//! Horizon shows a mod's options on its page in `Options > Mods`
//! (`docs/modding/src/how-to/mod-settings.md` in the pinned build): the mod declares them in
//! `Hooks::register` with `Registrar::register_setting(SettingSpec::…)` — a range or a toggle,
//! its label and tooltip translation keys and its default — and reads them back with the typed
//! client reads `setting_f64` / `setting_bool`, or as text with `Host::setting(mod_id, key)`.
//! Settings are client values; a dedicated server has none, which is why the config-file route
//! (`Hooks::register_configs`) exists for it and is left to a follow-up (see
//! `docs/KNOWN-ISSUES.md`, item 2).
//!
//! Terrain is sampled on worldgen worker threads, where no host is reachable. The values are
//! therefore mirrored into atomics: the kept value of every setting is read once while the mod
//! registers (`RegistrationContext::setting`), which is the only moment both sides allow, and
//! every fresh value comes back through `options > mods` → the game keeps it → the mod reads it
//! again on its next registration. One clamping rule, [`apply_range`], serves every source.

use crate::constants::{
    DEFAULT_CONTINENT_WAVELENGTH, DEFAULT_EROSE_STRENGTH, DEFAULT_RELIEF_SCALE,
    DEFAULT_RIDGE_SHARPNESS, DEFAULT_RIVER_WIDTH, MOD_ID,
};
use mod_api::{ClientHost, Registrar, RegistrationContext, SettingSpec};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const KEY_CONTINENT_SCALE: &str = "continent_scale";
pub const KEY_RELIEF_SCALE: &str = "relief_scale";
pub const KEY_RIDGE_SHARPNESS: &str = "ridge_sharpness";
pub const KEY_RIVER_WIDTH: &str = "river_width";
pub const KEY_VALLEY_CARVING: &str = "valley_carving";
pub const KEY_LOG_WORLDGEN_SUMMARY: &str = "log_worldgen_summary";

/// The menu the settings are shown on: `Options > Mods > Realistic Terrain > Config`.
pub const OPTIONS_PAGE: &str = "Options > Mods";

/// Percentages keep the worker-thread reads lock-free: `100` is the tuned default.
static CONTINENT_SCALE_PCT: AtomicU32 = AtomicU32::new(100);
static RELIEF_SCALE_PCT: AtomicU32 = AtomicU32::new(100);
static RIDGE_SHARPNESS_PCT: AtomicU32 = AtomicU32::new(135);
static RIVER_WIDTH_PCT: AtomicU32 = AtomicU32::new(100);
static VALLEY_CARVING_PCT: AtomicU32 = AtomicU32::new(100);
static LOG_SUMMARY: AtomicBool = AtomicBool::new(true);

/// Every range setting this mod declares: key, accepted percentage range and default.
const RANGES: [(&str, u32, u32, f64); 5] = [
    (KEY_CONTINENT_SCALE, 40, 250, 100.0),
    (KEY_RELIEF_SCALE, 40, 220, 100.0),
    (KEY_RIDGE_SHARPNESS, 80, 250, 135.0),
    (KEY_RIVER_WIDTH, 40, 220, 100.0),
    (KEY_VALLEY_CARVING, 30, 150, 100.0),
];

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

/// `config.realistic_terrain.<key>`: the label a setting shows, and with `.tooltip` its
/// tooltip. `tools/verify_assets.py` keeps the three `lang/` files in step with the `KEY_*`
/// constants above.
fn label(key: &str) -> String {
    format!("config.{MOD_ID}.{key}")
}

/// Declares the five range settings and the summary toggle on the mod's page.
///
/// Runs inside `Hooks::register`, the only place the game accepts settings. `Registrar` is the
/// union of the area registrars (`Registrar: … + SettingsRegistrar`), so the union trait is what
/// a hook receives and `register_setting` is in scope on it. A spec the API refuses (a malformed
/// key, a duplicate) cannot be corrected from here, so it is skipped and the terrain keeps that
/// key's tuned default.
pub fn register_settings(registrar: &mut dyn Registrar) {
    for (key, min, max, default) in RANGES {
        let spec = SettingSpec::range(
            key,
            label(key),
            f64::from(min),
            f64::from(max),
            5.0,
            default,
        )
        .tooltip(format!("{}.tooltip", label(key)));
        if registrar.register_setting(spec).is_err() {
            skip(key);
        }
    }

    let summary = KEY_LOG_WORLDGEN_SUMMARY;
    let spec = SettingSpec::toggle(summary, label(summary), true)
        .tooltip(format!("{}.tooltip", label(summary)));
    if registrar.register_setting(spec).is_err() {
        skip(summary);
    }
}

/// Mirrors the values the player already kept from an earlier session into the atomics.
///
/// `RegistrationContext::setting(mod_id, key)` answers the kept text of a registered setting at
/// the moment registration begins — the one point where both sides can read it, and the only
/// one a native mod gets before the first chunk is generated. `Ok(None)` (never changed) and a
/// refused read both leave the tuned default in place.
pub fn load_saved(ctx: &RegistrationContext) {
    for (key, ..) in RANGES {
        let kept = ctx.setting(MOD_ID, key).ok().flatten();
        apply_range(
            key,
            kept.as_deref().and_then(|text| text.parse::<f64>().ok()),
        );
    }
    let kept = ctx.setting(MOD_ID, KEY_LOG_WORLDGEN_SUMMARY).ok().flatten();
    apply_toggle(kept.as_deref().and_then(parse_bool));
}

/// Applies the value a player just picked on the mod's page, while a world is running, so a
/// slider takes effect on the next chunk without a restart.
///
/// `Hooks::setting_changed` is told only of this mod's own settings
/// (`hooks/setting_changed.rs`: `owner = "mod_id"`), and the value is kept before the hook runs,
/// so the typed client reads answer it. A key this mod did not declare reads as `None` and
/// changes nothing; a read on a side or phase that cannot answer it does the same.
pub fn apply_live(host: &dyn ClientHost, key: &str) {
    if key == KEY_LOG_WORLDGEN_SUMMARY {
        apply_toggle(host.setting_bool(key));
    } else {
        apply_range(key, host.setting_f64(key));
    }
}

/// Writes one range setting into its atomic, clamped to the declared range. `None` (a key this
/// mod does not declare, or a value the game does not have) leaves the current value alone
/// instead of resetting it.
pub fn apply_range(key: &str, value: Option<f64>) {
    let Some(value) = value else { return };
    let Some((_, min, max, _)) = RANGES.iter().copied().find(|(name, ..)| *name == key) else {
        return;
    };
    store_pct(
        key,
        value.round().clamp(f64::from(min), f64::from(max)) as u32,
    );
}

/// Writes the summary toggle into its atomic; `None` leaves it alone.
pub fn apply_toggle(value: Option<bool>) {
    if let Some(value) = value {
        LOG_SUMMARY.store(value, Ordering::Relaxed);
    }
}

fn store_pct(key: &str, pct: u32) {
    let slot = match key {
        KEY_CONTINENT_SCALE => &CONTINENT_SCALE_PCT,
        KEY_RELIEF_SCALE => &RELIEF_SCALE_PCT,
        KEY_RIDGE_SHARPNESS => &RIDGE_SHARPNESS_PCT,
        KEY_RIVER_WIDTH => &RIVER_WIDTH_PCT,
        KEY_VALLEY_CARVING => &VALLEY_CARVING_PCT,
        _ => return,
    };
    slot.store(pct, Ordering::Relaxed);
}

/// A kept toggle, spelled the way the API keeps one.
fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" | "on" | "yes" | "1" => Some(true),
        "false" | "off" | "no" | "0" => Some(false),
        _ => None,
    }
}

/// A refused setting is a bug in this module's own key, and the tests below catch it first; in
/// a running game the mod must not panic, so the tuned default stays.
#[inline]
fn skip(key: &str) {
    debug_assert!(
        RANGES.iter().any(|(name, ..)| *name == key) || key == KEY_LOG_WORLDGEN_SUMMARY,
        "{key} is not a setting this mod declares"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_tuned_terrain() {
        let params = TerrainParams::default();
        assert!((params.relief_scale - DEFAULT_RELIEF_SCALE).abs() < f64::EPSILON);
        assert!((params.ridge_sharpness - DEFAULT_RIDGE_SHARPNESS).abs() < f64::EPSILON);
        assert!((params.continent_wavelength - DEFAULT_CONTINENT_WAVELENGTH).abs() < f64::EPSILON);
        assert!((params.valley_carving - DEFAULT_EROSE_STRENGTH).abs() < f64::EPSILON);
    }

    #[test]
    fn every_setting_has_a_range_a_default_and_a_label() {
        for (key, min, max, default) in RANGES {
            assert!(min < max, "{key}: empty range");
            assert!(
                f64::from(min) <= default && default <= f64::from(max),
                "{key}: default outside its range"
            );
            assert!(label(key).starts_with("config.realistic_terrain."));
            assert!(label(key).ends_with(key));
        }
        assert_eq!(OPTIONS_PAGE, "Options > Mods");
        let keys: Vec<&str> = RANGES.iter().map(|(key, ..)| *key).collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(keys.len(), sorted.len(), "a key is declared twice");
    }

    #[test]
    fn a_value_is_clamped_to_its_range() {
        apply_range(KEY_RELIEF_SCALE, Some(9_999.0));
        assert_eq!(RELIEF_SCALE_PCT.load(Ordering::Relaxed), 220);
        apply_range(KEY_RELIEF_SCALE, Some(-5.0));
        assert_eq!(RELIEF_SCALE_PCT.load(Ordering::Relaxed), 40);
        apply_range(KEY_RELIEF_SCALE, Some(120.4));
        assert_eq!(RELIEF_SCALE_PCT.load(Ordering::Relaxed), 120);
        apply_range(KEY_RELIEF_SCALE, Some(100.0));
    }

    #[test]
    fn a_missing_value_keeps_the_current_one() {
        apply_range(KEY_RIVER_WIDTH, Some(150.0));
        apply_range(KEY_RIVER_WIDTH, None);
        apply_range("not_a_setting", Some(10.0));
        assert_eq!(RIVER_WIDTH_PCT.load(Ordering::Relaxed), 150);
        apply_toggle(Some(false));
        apply_toggle(None);
        assert!(!log_summary_enabled());
        apply_toggle(Some(true));
        assert!(log_summary_enabled());
        apply_range(KEY_RIVER_WIDTH, Some(100.0));
    }

    #[test]
    fn kept_values_parse_the_way_the_api_stores_them() {
        assert_eq!("120".parse::<f64>().ok(), Some(120.0));
        assert_eq!("120.5".parse::<f64>().ok(), Some(120.5));
        assert_eq!(parse_bool("true"), Some(true));
        assert_eq!(parse_bool("false"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
        apply_range(KEY_CONTINENT_SCALE, "180".parse::<f64>().ok());
        assert_eq!(CONTINENT_SCALE_PCT.load(Ordering::Relaxed), 180);
        apply_range(KEY_CONTINENT_SCALE, Some(100.0));
    }

    #[test]
    fn an_undeclared_key_never_moves_a_value() {
        // `apply_live` hands the host's answer straight to `apply_range`; this is that path
        // with the answer a key that is not a setting gives (`None`).
        apply_range(KEY_VALLEY_CARVING, Some(140.0));
        apply_range("ridge_sharpness_typo", Some(10.0));
        apply_toggle(None);
        assert_eq!(VALLEY_CARVING_PCT.load(Ordering::Relaxed), 140);
        apply_range(KEY_VALLEY_CARVING, Some(100.0));
    }

    #[test]
    fn the_parameters_follow_the_percentages() {
        apply_range(KEY_CONTINENT_SCALE, Some(200.0));
        apply_range(KEY_RIDGE_SHARPNESS, Some(90.0));
        let params = current_params();
        assert!((params.continent_scale_factor - 2.0).abs() < f64::EPSILON);
        assert!((params.continent_wavelength - 2.0 * DEFAULT_CONTINENT_WAVELENGTH).abs() < 1e-9);
        assert!((params.ridge_sharpness - 0.9).abs() < 1e-9);
        apply_range(KEY_CONTINENT_SCALE, Some(100.0));
        apply_range(KEY_RIDGE_SHARPNESS, Some(135.0));
    }
}
