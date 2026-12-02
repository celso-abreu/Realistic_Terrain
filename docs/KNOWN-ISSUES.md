# Known issues

Everything that still stands between this repository and a `.hmod` that players
can install, with what to do about each item. `docs/WORKLOG.md` is the change
log; this page is the current state.

---

## 1. The pinned Horizon SDK build is not publicly fetchable

**Symptom.** `cargo horizon-mod build` cannot run, and neither can
`cargo install --locked --git https://github.com/horizon-rust/horizon --rev f1bb66f353cf67f2aa4665293fc75c8d91186fc7 cargo-horizon-mod`:

```text
remote: Repository not found.
fatal: repository 'https://github.com/horizon-rust/horizon/' not found
```

`https://github.com/horizon-rust/horizon` answers **404** for anonymous users,
for `api.github.com/repos/horizon-rust/horizon`, for `codeload` and for
`git ls-remote`. The organization page lists the repository as public, so the
whole *organization* is not visible to this account: the build the mod pins in
`[native] horizon` (and the `horizon-mixins` revision in `[native] mixins`)
cannot be downloaded from here or from GitHub Actions.

**What this blocks.**

- `realistic_terrain.hmod`: no binary can be packed, so no Release can carry one.
  The `Release` workflow will refuse to publish an artifact-less release rather
  than ship something broken.
- The authoritative `cargo horizon-mod check` pass.

**What still works.** Everything that does not need the SDK:

- `tools/verify_assets.py` (manifests, native package layout, JSON, icon, lang
  parity, workflow pins, README/tree drift);
- `tools/sdk_stub.py` + `cargo clippy`/`cargo test --lib` — the real engine
  source, compiled and unit-tested against a stub of the mod API;
- `tools/preview_terrain.py` and `tools/build_pages.py`.

**CI behaviour.** The `sdk-pack` job first runs `git ls-remote` against the
pinned repository. When the pin is not advertised it writes a warning to the job
summary and skips pack/check, instead of failing a pull request because a
third-party repository is unreachable. As soon as the pin resolves, the same job
installs `cargo-horizon-mod`, packs and checks the `.hmod` — no workflow change
needed.

**What to do, in order:**

1. **Build it locally, without the release.** `python3 tools/build_hmod.py`
   (on Windows: `py tools\build_hmod.py`) clones the public mirror
   `rdbtCVS/horizon`, drops a copy of this repository into it with the
   `horizon-mod-api` path pointed at that tree and builds there — the supported
   `sdk_fetch::game_tree` route, which fetches **no** SDK. Nothing is forged and
   the repository is untouched (`target/` only). `docs/BUILD-HMOD.md` is the
   step-by-step for a Windows machine with the launcher. The first run compiles
   the game from source: 30–60 minutes, ~15 GB under `target/`.
2. **Publish `horizon-rust/horizon`** with the pinned build (and confirm
   `horizon-mixins` at `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`), then re-run
   `CI` → `sdk-pack` and the `Release` workflow with `tag: v0.1.0`. This is the
   only route that also gives a package portable across Nightlies.
3. **Repin to a public build**: `cargo horizon-mod pin <build>` (updates
   `[native] horizon`), then `python3 tools/verify_assets.py` — it checks that
   every workflow's `HORIZON_SDK_COMMIT` matches the manifest — and commit both.
   Note the mirror carries **no** `sdk-*` releases today, so this repins to
   nothing fetchable; it becomes an option only if the mirror publishes assets.

The local route (1) is exact-build-only unless the mirror's tree carries the
pinned surface: with no published surface there is nothing to scan the uses
table against, and `cargo horizon-mod build` says so. It also cannot rebuild the
wasm standard library (`-Zbuild-std`, a nightly), so if the packager asks for
it, no `.hmod` can be produced until the release is back.

---

## 2. The API surface is verified against a stub mirrored from the pin

The engine was compiled and linted against `tools/sdk_stub.py`, a stub of
`mod_api` whose shapes were read directly from the pinned tree
(`f1bb66f353cf67f2aa4665293fc75c8d91186fc7`). Every item `src/` uses was checked
in that tree — file, symbol and signature — not guessed:

| Used in `src/` | Source in the pinned tree |
| --- | --- |
| `#[mod_api::horizon_mod] impl Hooks` at the crate root | `docs/modding/src/start/writing-hooks.md` |
| `Hooks::register(&self, &mut dyn Registrar, &RegistrationContext)` | generated hook surface (`native_hooks/`) |
| `Hooks::player_logged_in(&self, &mut dyn ServerHost, &mut PlayerLoggedInEvent<'_>)` | `docs/modding/src/how-to/world/delayed-tasks.md` |
| `ChunkGenerator`, `BiomeSource`, `DensityFunctionType` + `register_*` | `crates/horizon-mod-vocab/src/parts/` |
| `Registrar::declare_biome_region` / `BiomeRegion` | `parts/biome_region.rs` |
| `DimensionSettings` (`..Default::default()`; `noise_settings`, `sea_level`) | `world/dimension.rs:92-181` |
| `Registrar::block_key(&mut self, &str) -> BlockKey` | `parts/blocks.rs:133` |
| `SettingSpec::{range, toggle}(…).tooltip(…)` + `SettingsRegistrar::register_setting` | `crates/horizon-mod-vocab/src/content/mod_settings.rs` |
| `RegistrationContext::setting(mod_id, key) -> Result<Option<String>, …>` | `world/phase.rs:661`, kept-value reads |
| `Hooks::setting_changed(&self, &mut dyn ClientHost, &mut SettingChangedEvent<'_>)` | `hooks/setting_changed.rs` (`owner = "mod_id"`) + the generator's own fixture, `api-gen/src/dispatch.rs:2069` |
| `ClientHost::setting_f64` / `setting_bool` | `host/config.rs:209,219` |
| `DensityFunction::{range, varies_with_y, sample, fill}` | `world/density_function.rs:26-75` |
| `ServerHost::player_tell(PlayerRef, Text) -> Result<bool, TextFormError>` | `host/players.rs:652`, `text/mod.rs:220` |

A slider moved on the mod's page is therefore applied **live**: the game keeps
the value, `setting_changed` fires for this mod only, and `apply_live` copies the
typed read into the atomics the worker threads sample — the next chunk uses the
new value, no restart.

Two consequences worth recording:

- **Settings are client-side.** A dedicated server has no settings to read, and
  the mod has no config file yet (`Hooks::register_configs` +
  `config_loading`/`config_reloading`) — so a server owner cannot retune the
  terrain, only players can. Adding the `[terrain]` file is issue 2b below.
- **A refused setting never blocks worldgen.** `register_settings` skips a spec
  the API rejects and the tuned default stays; the terrain code never reads the
  host.

### 2b. Terrain config file for dedicated servers (open)

`Config { mod_id, kind: ConfigKind, file, default }` and
`Hooks::config_loading(&ConfigFile)` / `config_reloading` exist in the pin and
were read, but their listener argument types are not generated in the visible
sources, so they are **not** wired yet. A wrong signature would break the whole
mod build; the settings path above is what the pinned docs spell out.

The port stays small: `Config::new(MOD_ID, &ConfigKind::Common, DEFAULT)`
pushed from `register_configs`, parsed by the same line parser that clamps
`apply_range`, so both sources share one clamp. Until then,
`docs/KNOWN-ISSUES.md` says so in the README too.

---

## 3. GitHub Pages must be enabled once, by hand

**Symptom.** The `Deploy GitHub Pages` run on `main` ends with:

```text
HttpError: Resource not accessible by integration
  https://docs.github.com/rest/pages/pages#create-a-apiname-pages-site
```

**Why.** The repository has no Pages site yet, and the workflow token
(`GITHUB_TOKEN`) is not allowed to *create* one (`POST /repos/…/pages` answers
`403 Resource not accessible by integration`). `actions/configure-pages` with
`enablement: true` cannot help against that, and no repository change can
either: it is an account/organization permission.

**What happens meanwhile.** `pages.yml` builds and verifies the whole bundle
(`_site/index.html`, `app.js`, `styles.css`, the icons, the seed map and
`build-info.json`) and then writes a notice in the job summary — it does **not**
fail. Also, Pages is not required to ship the mod: the portal is documentation,
and the `.hmod` is a Release asset.

**Fix (one click + one re-run).**

1. **Settings → Pages**
2. *Build and deployment* → **Source: GitHub Actions**
3. Re-run `Deploy GitHub Pages` (or push to `main`).

The portal then lives at <https://celso-abreu.github.io/Realistic_Terrain/> and
the workflow deploys on every push to `main` without further changes.

## 4. No in-game validation yet

Nothing here has been loaded by the Horizon Launcher: this environment has no
launcher, no game and no GPU. What was verified instead:

- 22 unit tests over the engine, the settings path and the density-fill contract (hash determinism and avalanche, noise bounds,
  ridged-multifractal range, domain-warp smoothness, C¹ monotone splines, the
  coastline crossing sea level, erosion → relief ordering, river suppression in
  deep ocean, channel excavation below sea level, Y bounds and reproducibility
  of column sampling, biome index validity, the height distribution reaching the
  alpine band, rivers staying inland, `relief_scale` actually changing shape, and
  every settings key clamping to its declared range while a missing value keeps
  the current one);
- a seed-exact offline render (`tools/preview_terrain.py`), checked against the
  Rust engine sample for sample;
- a clean `cargo clippy` at the mod's own lint level (`-D warnings`).

Expected behaviour once built, from `src/` and the README:

- the Overworld gains the `realistic_terrain:cordillera` biome region
  (`weight = 6`);
- the custom dimension `realistic_terrain:frontier` (Y −64..320) is generated by
  `realistic_terrain:frontier` + `realistic_terrain:continental_biomes`;
- `realistic_terrain:tectonic_relief` can be used from density-function JSON.

---

## 5. Non-blocking notes

- **The macOS CI leg is pinned to `macos-15-intel`.** GitHub's Apple-silicon pool
  (`macos-latest`) has been short on capacity since 2026-11-26 and cancels hosted
  macOS arm64 jobs before they start ("not acquired by Runner of type hosted",
  zero steps, ~15 minutes), which turns a run red for no code reason. The Intel
  pool is separate and still assigns runners. No workflow setting can bound
  queue time; if Intel capacity also dries up, the fix is another pool, not a
  retry — and when GitHub retires the Intel images (announced for August 2027)
  the row moves back to an arm64 label. The check name comes from the matrix's
  `platform` key exactly so that move needs no other change.
- **`--sync-docs` is for maintainers.** `tools/build_pages.py --sync-docs`
  rewrites `docs/build-info.json`; CI uses `--out _site` and never commits.
- **`tools/sdk_stub.py` is not the SDK.** It is a shape-compatible stub for
  offline linting and tests; `cargo horizon-mod build` stays the authority.
- **Shape constants live in two places.** `src/generator.rs` holds
  `CONTINENT_GAIN`, `EROSION_GAIN`, `RIDGE_EXPONENT`; `tools/preview_terrain.py`
  mirrors them (plus the salts) for the offline render. Change both, re-render
  `docs/assets/preview_seed_2026.png` and refresh the numbers in `docs/app.js`
  (`MAP_STATS`).
- **Version bumps** must touch `horizon-mod.toml` and `Cargo.toml` together
  (`tools/verify_assets.py` enforces it) plus a `## \`vX.Y.Z\`` entry in
  `CHANGELOG.md` and the `vX.Y.Z` badge in `README.md`.
