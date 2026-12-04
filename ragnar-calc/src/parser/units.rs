// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — unit conversion table, split for the file budget.

/// Unit conversion table — factor to the SI-ish base of its kind,
/// or affine for temperatures. `5cm in inch` reads naturally and
/// evaluates exactly; unknown units simply error out.
pub(crate) fn convert(v: f64, from: &str, to: &str) -> Result<f64, String> {
    // (canonical, factor-to-canonical) — lengths in meter,
    // masses in gram, volumes in liter.
    let lin: &[(&[&str], f64)] = &[
        (&["mm", "millimeter"], 0.001),
        (&["cm", "centimeter", "zentimeter"], 0.01),
        (&["m", "meter"], 1.0),
        (&["km", "kilometer"], 1000.0),
        (&["inch", "zoll"], 0.0254),
        (&["ft", "foot", "feet", "fuss"], 0.3048),
        (&["yd", "yard"], 0.9144),
        (&["mi", "mile", "meile"], 1609.344),
        (&["mg", "milligram"], 0.001),
        (&["g", "gram", "gramm"], 1.0),
        (&["kg", "kilogram", "kilogramm"], 1000.0),
        (&["t", "tonne"], 1.0e6),
        (&["oz", "ounce", "unze"], 28.349523125),
        (&["lb", "pound", "pfund"], 453.59237),
        (&["ml", "milliliter"], 0.001),
        (&["l", "liter"], 1.0),
        (&["gal", "gallon", "gallone"], 3.785411784),
    ];
    let lookup = |u: &str| -> Option<(usize, f64)> {
        lin.iter().enumerate().find_map(|(i, (names, f))| {
            if names.contains(&u) { Some((i, *f)) } else { None }
        })
    };
    // Temperatures need affine math and never mix with the rest.
    let temp = |u: &str| -> Option<u8> {
        match u {
            "c" | "celsius" => Some(0),
            "f" | "fahrenheit" => Some(1),
            "k" | "kelvin" => Some(2),
            _ => None,
        }
    };
    if let (Some(a), Some(b)) = (temp(from), temp(to)) {
        let c = match a {
            0 => v,
            1 => (v - 32.0) * 5.0 / 9.0,
            _ => v - 273.15,
        };
        return Ok(match b {
            0 => c,
            1 => c * 9.0 / 5.0 + 32.0,
            _ => c + 273.15,
        });
    }
    let (Some((ia, fa)), Some((ib, fb))) = (lookup(from), lookup(to)) else {
        return Err(format!("unknown unit '{from}' or '{to}'"));
    };
    // Kinds must match — no centimeters into grams. The table is
    // grouped: indices 0..8 length, 8..14 mass, 14.. volume.
    let kind = |i: usize| if i < 8 { 0 } else if i < 14 { 1 } else { 2 };
    if kind(ia) != kind(ib) {
        return Err("unit kinds do not match".into());
    }
    Ok(v * fa / fb)
}

