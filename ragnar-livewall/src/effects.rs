// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-livewall — per-image effect configuration
//
// Reads ~/.config/ragnar-settings/livewall-effects.ini, written
// by the effects editor in ragnar-settings. One section per
// wallpaper (full image path; a basename section matches as a
// fallback). Regions are fractions of the image with y from the
// top; several regions per effect are separated by semicolons.
//
//   [/full/path/wallpaper.png]
//   aurora = true
//   aurora.region = 0.0,0.0,1.0,1.0
//   aurora.intensity = 1.0
//   stars = true
//   stars.region = 0.0,0.0,0.5,0.4 ; 0.6,0.05,0.4,0.3
//   stars.density = 0.7
//   stars.speed = 1.0
//   mist = true
//   mist.region = 0.0,0.55,1.0,0.3 ; 0.0,0.0,0.2,0.4
//   mist.opacity = 0.35
//   mist.drift = 1.0
//
// The same scheme applies to snow (.density .speed), rain
// (.strength .speed), fireflies (.density .speed) and clouds
// (.opacity .speed).

use std::path::{Path, PathBuf};

/// Up to four regions per effect — the shader loops a fixed
/// vec4[4] and stops at the region count.
pub const MAX_REGIONS: usize = 4;

/// Flat, uniform-ready effect set. Rects are x,y,w,h fractions
/// (y from top). The *-tuples carry a count/enabled flag as
/// their last component so a disabled effect is just zeros to
/// the shader.
#[derive(Clone)]
pub struct Fx {
    pub aurora_rect: [f32; 4],
    /// intensity, enabled
    pub aurora: [f32; 2],
    pub stars_rects: [[f32; 4]; MAX_REGIONS],
    /// density, speed, region count
    pub stars: [f32; 3],
    pub mist_rects: [[f32; 4]; MAX_REGIONS],
    /// opacity, drift, region count
    pub mist: [f32; 3],
    pub snow_rects: [[f32; 4]; MAX_REGIONS],
    /// density, fall speed, region count
    pub snow: [f32; 3],
    pub rain_rects: [[f32; 4]; MAX_REGIONS],
    /// strength, speed, region count
    pub rain: [f32; 3],
    pub fly_rects: [[f32; 4]; MAX_REGIONS],
    /// density, drift speed, region count
    pub fly: [f32; 3],
    pub cloud_rects: [[f32; 4]; MAX_REGIONS],
    /// opacity, speed, region count
    pub cloud: [f32; 3],
}

impl Default for Fx {
    /// No configuration: the aurora runs in its classic
    /// full-image band (the look that was field-approved),
    /// stars and mist stay off.
    fn default() -> Self {
        Self {
            aurora_rect: [0.0, 0.0, 1.0, 1.0],
            aurora: [1.0, 1.0],
            stars_rects: [[0.0; 4]; MAX_REGIONS],
            stars: [0.7, 1.0, 0.0],
            mist_rects: [[0.0; 4]; MAX_REGIONS],
            mist: [0.35, 1.0, 0.0],
            snow_rects: [[0.0; 4]; MAX_REGIONS],
            snow: [0.7, 1.0, 0.0],
            rain_rects: [[0.0; 4]; MAX_REGIONS],
            rain: [0.6, 1.0, 0.0],
            fly_rects: [[0.0; 4]; MAX_REGIONS],
            fly: [0.6, 1.0, 0.0],
            cloud_rects: [[0.0; 4]; MAX_REGIONS],
            cloud: [0.4, 1.0, 0.0],
        }
    }
}

impl Fx {
    /// Fast effects need the 30 fps cadence to move fluidly;
    /// aurora, mist and clouds crawl slowly enough for 15 fps.
    /// Drives the scene's frame skip: slow scenes render every
    /// second tick at half the GPU cost.
    pub fn needs_fast_clock(&self) -> bool {
        self.snow[2] > 0.0 || self.rain[2] > 0.0 || self.fly[2] > 0.0
    }
}

/// Path of the shared effects file.
pub fn ini_path() -> PathBuf {
    let mut p = dirs_config();
    p.push("ragnar-settings");
    p.push("livewall-effects.ini");
    p
}

fn dirs_config() -> PathBuf {
    if let Ok(c) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(c);
    }
    let mut p = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    p.push(".config");
    p
}

/// Load the Fx for `image` — matches the section whose name is
/// the full path, else one equal to the file's basename.
pub fn load(image: &Path) -> Fx {
    let mut fx = load_user(image);
    apply_seasonal(&mut fx);
    fx
}

fn load_user(image: &Path) -> Fx {
    let mut fx = Fx::default();
    let Ok(text) = std::fs::read_to_string(ini_path()) else {
        return fx;
    };
    let base = image.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let full = image.to_string_lossy();

    // Collect the matching section's pairs first — `enabled`
    // must gate the region count, so evaluation order cannot
    // depend on key order inside the file.
    let mut in_section = false;
    let mut kv: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let name = line.trim_matches(|c| c == '[' || c == ']');
            in_section = name == full.as_ref() || name == base;
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            kv.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let get = |k: &str| kv.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str());
    if let Some(v) = get("aurora") {
        fx.aurora[1] = bool_f(v);
    }
    if let Some(v) = get("aurora.region") {
        if let Some(r) = rects(v).first() {
            fx.aurora_rect = *r;
        }
    }
    if let Some(v) = get("aurora.intensity") {
        fx.aurora[0] = parse_f(v, 1.0).clamp(0.0, 2.0);
    }
    // Multi-region effects, all sharing one parse pattern:
    // (prefix, param1 key, param2 key, default1, default2)
    let spec = |prefix: &str, k1: &str, k2: &str,
                    d1: f32, d2: f32|
     -> ([[f32; 4]; MAX_REGIONS], [f32; 3]) {
        let mut rs = [[0.0; 4]; MAX_REGIONS];
        if let Some(v) = get(&format!("{prefix}.region")) {
            rs = rects(v);
        }
        // Count = enabled ? number of configured regions : 0.
        let n = if get(prefix).is_some_and(bool) {
            rs.iter().filter(|r| r[2] > 0.0).count() as f32
        } else {
            0.0
        };
        let p1 = get(&format!("{prefix}.{k1}"))
            .map(|v| parse_f(v, d1))
            .unwrap_or(d1)
            .clamp(0.0, if d1 >= 1.5 { 2.0 } else { 1.0 });
        let p2 = get(&format!("{prefix}.{k2}"))
            .map(|v| parse_f(v, d2))
            .unwrap_or(d2)
            .clamp(0.0, 4.0);
        (rs, [p1, p2, n])
    };
    (fx.stars_rects, fx.stars) = spec("stars", "density", "speed", 0.7, 1.0);
    (fx.mist_rects, fx.mist) = spec("mist", "opacity", "drift", 0.35, 1.0);
    (fx.snow_rects, fx.snow) = spec("snow", "density", "speed", 0.7, 1.0);
    (fx.rain_rects, fx.rain) = spec("rain", "strength", "speed", 0.6, 1.0);
    (fx.fly_rects, fx.fly) = spec("fireflies", "density", "speed", 0.6, 1.0);
    (fx.cloud_rects, fx.cloud) = spec("clouds", "opacity", "speed", 0.4, 1.0);
    fx
}

fn bool(v: &str) -> bool {
    matches!(v, "true" | "yes" | "on" | "1")
}

fn bool_f(v: &str) -> f32 {
    if bool(v) { 1.0 } else { 0.0 }
}

fn parse_f(v: &str, def: f32) -> f32 {
    v.parse().unwrap_or(def)
}

/// "x,y,w,h ; x,y,w,h ; …" — up to MAX_REGIONS rects.
fn rects(v: &str) -> [[f32; 4]; MAX_REGIONS] {
    let mut out = [[0.0; 4]; MAX_REGIONS];
    for (i, part) in v.split(';').take(MAX_REGIONS).enumerate() {
        for (j, n) in part.split(',').take(4).enumerate() {
            out[i][j] = n.trim().parse().unwrap_or(0.0);
        }
    }
    out
}

/// `[behaviour] fullscreen_pause` in the effects ini — whether
/// the wallpaper sleeps at zero GPU cost while a fullscreen app
/// covers a monitor. Default on: resources belong to the game or
/// the film, not to a hidden wallpaper. Users with hardware to
/// spare can opt out in the settings.
pub fn fullscreen_pause() -> bool {
    let Ok(text) = std::fs::read_to_string(ini_path()) else { return true };
    let mut in_beh = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_beh = t.trim_matches(|c| c == '[' || c == ']') == "behaviour";
            continue;
        }
        if in_beh {
            if let Some((k, v)) = t.split_once('=') {
                if k.trim() == "fullscreen_pause" {
                    return v.trim() != "false";
                }
            }
        }
    }
    true
}

/// Seasonal configuration from the ini's `[seasonal]` section:
/// `enabled` (default on — it never overrides user configuration
/// and vanishes the day after) and `override` (default empty).
/// The override pins the overlay to one festival regardless of
/// the calendar — meant for recordings and tests, written by the
/// `ragnar-season` helper; `off` suppresses even a real festival
/// day without touching the enabled flag.
fn seasonal_conf() -> (bool, Option<ragnar_shared::calendar::Festival>) {
    use ragnar_shared::calendar::Festival as F;
    let mut enabled = true;
    let mut pinned = None;
    let mut suppress = false;
    let Ok(text) = std::fs::read_to_string(ini_path()) else { return (enabled, pinned) };
    let mut in_seasonal = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_seasonal = line.trim_matches(|c| c == '[' || c == ']') == "seasonal";
            continue;
        }
        if !in_seasonal {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match (k.trim(), v.trim()) {
                ("enabled", v) => enabled = v != "false",
                ("override", v) => match v.to_ascii_lowercase().as_str() {
                    "jol" | "jul" | "midwinter" => pinned = Some(F::Jol),
                    "ostara" => pinned = Some(F::Ostara),
                    "midsummer" | "mittsommer" => pinned = Some(F::Midsummer),
                    "harvest" | "harvestequinox" | "ernte" => pinned = Some(F::HarvestEquinox),
                    "winternights" | "winternächte" => pinned = Some(F::Winternights),
                    "freyfaxi" => pinned = Some(F::Freyfaxi),
                    "off" | "none" => suppress = true,
                    _ => {}
                },
                _ => {}
            }
        }
    }
    (enabled && !suppress, pinned)
}

/// Festival-day overlay — applied AFTER the user's own configuration
/// is final. Principles: the ini is never written, an effect the
/// user already enabled stays exactly as configured (theirs wins),
/// and the effect is a gentle full-screen layer with moderate
/// parameters — a nod to the day, not a spectacle. The calendar
/// truth comes from ragnar-shared; effects use only what the
/// shader already knows.
fn apply_seasonal(fx: &mut Fx) {
    let (enabled, pinned) = seasonal_conf();
    if !enabled {
        return;
    }
    let fest = match pinned {
        Some(f) => Some(f),
        None => {
            let Ok(now) = gtk4::glib::DateTime::now_local() else { return };
            ragnar_shared::calendar::festival_on(
                now.year(),
                now.month() as u32,
                now.day_of_month() as u32,
            )
        }
    };
    use ragnar_shared::calendar::Festival as F;
    let full = [0.0, 0.0, 1.0, 1.0];
    // The precedence rule, exactly as decided: neutral atmosphere
    // (aurora, stars, mist, clouds) always stays as the user
    // configured it — the season ADDS itself. But precipitation
    // contradicting the season yields for the tide: whoever
    // enabled seasonal effects chose that the season wins — snow
    // does not fall at midsummer and fireflies do not fly through
    // Jol. Everything happens in memory only: the ini is never
    // touched, so the user's own configuration simply returns
    // when the tide departs.
    enum P { Snow, Rain, Fly }
    let suspend_precip = |fx: &mut Fx, keep: &P| {
        if !matches!(keep, P::Snow) { fx.snow_rects = [[0.0; 4]; MAX_REGIONS]; fx.snow[2] = 0.0; }
        if !matches!(keep, P::Rain) { fx.rain_rects = [[0.0; 4]; MAX_REGIONS]; fx.rain[2] = 0.0; }
        if !matches!(keep, P::Fly)  { fx.fly_rects = [[0.0; 4]; MAX_REGIONS]; fx.fly[2] = 0.0; }
    };
    match fest {
        // Midwinter and deepest winter: snow over the whole scene.
        Some(F::Jol) => {
            suspend_precip(fx, &P::Snow);
            fx.snow_rects[0] = full;
            fx.snow = [0.7, 1.0, 1.0];
        }
        Some(F::Thorrablot) => {
            suspend_precip(fx, &P::Snow);
            fx.snow_rects[0] = full;
            fx.snow = [0.5, 1.0, 1.0];
        }
        // The longest day and first harvest: fireflies.
        Some(F::Midsummer) => {
            suspend_precip(fx, &P::Fly);
            fx.fly_rects[0] = full;
            fx.fly = [0.6, 1.0, 1.0];
        }
        Some(F::Freyfaxi) => {
            suspend_precip(fx, &P::Fly);
            fx.fly_rects[0] = full;
            fx.fly = [0.5, 1.0, 1.0];
        }
        // Harvest home and spring equinox: gentle rain.
        Some(F::HarvestEquinox) => {
            suspend_precip(fx, &P::Rain);
            fx.rain_rects[0] = full;
            fx.rain = [0.4, 1.0, 1.0];
        }
        Some(F::Ostara) => {
            suspend_precip(fx, &P::Rain);
            fx.rain_rects[0] = full;
            fx.rain = [0.3, 1.0, 1.0];
        }
        // Mist and clouds are atmosphere, not precipitation: they
        // never contradict a user setting, they simply join it —
        // unless the user already runs the same effect, which then
        // keeps its own shape exactly.
        Some(F::Winternights) if fx.mist[2] == 0.0 => {
            fx.mist_rects[0] = full;
            fx.mist = [0.35, 1.0, 1.0];
        }
        Some(F::Disting) if fx.mist[2] == 0.0 => {
            fx.mist_rects[0] = full;
            fx.mist = [0.3, 1.0, 1.0];
        }
        Some(F::Sigrblot) if fx.cloud[2] == 0.0 => {
            fx.cloud_rects[0] = full;
            fx.cloud = [0.3, 1.0, 1.0];
        }
        _ => {}
    }
}
