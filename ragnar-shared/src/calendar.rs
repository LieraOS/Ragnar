// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-shared — festival calendar for the Ragnar year.
//
// Single source of truth for "which festival is today": both
// ragnar-raven (the greeting) and ragnar-livewall (the seasonal
// effect layer) ask this module — they must never drift apart.
//
// Solstices and equinoxes are computed astronomically with the
// Meeus algorithm (Astronomical Algorithms, ch. 27): mean instant
// polynomials plus the 24-term periodic correction. Accurate to
// about a minute for 1951–2050 — far beyond what a desktop needs —
// without any network access. Constants verified against the
// published book text, not memory.
//
// Fixed-date festivals follow modern Ásatrú practice; the
// historical moon-calendar binding is unrecoverable in places and
// this is a living tradition, not an archaeology exam.

/// A festival in the Ragnar year. Display names stay out of here —
/// the consumers translate; this is pure calendar truth.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Festival {
    /// Winter solstice — midwinter, the start of the Jól tide.
    Jol,
    /// Spring equinox.
    Ostara,
    /// Summer solstice — the longest day.
    Midsummer,
    /// Autumn equinox — harvest home.
    HarvestEquinox,
    /// Winternights, fixed 31 October in modern practice.
    Winternights,
    /// Freyfaxi / first harvest, fixed 1 August in modern practice.
    Freyfaxi,
    /// Sigrblót / sumarmál — victory sacrifice at summer's onset,
    /// attested in Ynglinga saga. The old calendar's second hinge:
    /// Iceland still celebrates the first day of summer. The
    /// historical date moved with the week-calendar (Thursday
    /// between 19–25 April); the fixed approximation is 19 April.
    Sigrblot,
    /// Þorrablót — midwinter feast of the month Þorri, attested in
    /// later Icelandic tradition and alive today. Þorri began on a
    /// Friday in the latter half of January; fixed approx. 20 Jan.
    Thorrablot,
    /// Disting — the dísablót and thing of Uppsala in the month of
    /// Gói (~February), the market name surviving into modern times.
    /// Fixed approximation: 2 February.
    Disting,
}

/// Julian Day Number of the December solstice, June solstice, and
/// the two equinoxes for `year`, in Dynamical Time. Meeus Table
/// 27.B polynomials (years 1000–3000) plus the Table 27.C correction.
fn solstice_jde(year: i32, which: usize) -> f64 {
    // [March, June, September, December] mean-instant coefficients.
    const TAB: [[f64; 5]; 4] = [
        [2451623.80984, 365242.37404, 0.05169, -0.00411, -0.00057],
        [2451716.56767, 365241.62603, 0.00325, 0.00888, -0.00030],
        [2451810.21715, 365242.01767, -0.11575, 0.00337, 0.00078],
        [2451900.05952, 365242.74049, -0.06223, -0.00823, 0.00032],
    ];
    const TERMS: [(f64, f64, f64); 24] = [
        (485.0, 324.96, 1934.136), (203.0, 337.23, 32964.467),
        (199.0, 342.08, 20.186),   (182.0, 27.85, 445267.112),
        (156.0, 73.14, 45036.886), (136.0, 171.52, 22518.443),
        (77.0, 222.54, 65928.934), (74.0, 296.72, 3034.906),
        (70.0, 243.58, 9037.513),  (58.0, 119.81, 33718.147),
        (52.0, 297.17, 150.678),   (50.0, 21.02, 2281.226),
        (45.0, 247.54, 29929.562), (44.0, 325.15, 31555.956),
        (29.0, 60.93, 4443.417),   (18.0, 155.12, 67555.328),
        (17.0, 288.79, 4562.452),  (16.0, 198.04, 62894.029),
        (14.0, 199.76, 31436.921), (12.0, 95.39, 14577.848),
        (12.0, 287.11, 31931.756), (12.0, 320.81, 34777.259),
        (9.0, 227.73, 1222.114),   (8.0, 15.45, 16859.074),
    ];
    let y = (year - 2000) as f64 / 1000.0;
    let c = TAB[which];
    let jde0 = c[0] + c[1] * y + c[2] * y * y + c[3] * y.powi(3) + c[4] * y.powi(4);
    let t = (jde0 - 2451545.0) / 36525.0;
    let w = (35999.373 * t - 2.47).to_radians();
    let dl = 1.0 + 0.0334 * w.cos() + 0.0007 * (2.0 * w).cos();
    let s: f64 = TERMS
        .iter()
        .map(|(a, b, cc)| a * (b + cc * t).to_radians().cos())
        .sum();
    jde0 + 0.00001 * s / dl
}

/// Civil date (proleptic Gregorian, in the ephemeris-time scale —
/// the ~1 minute ΔT offset to UTC is irrelevant next to timezone
/// offsets of hours) for a Julian Ephemeris Day. Standard
/// Fliegel–Van Flandern conversion. Returns (year, month, day).
fn jde_to_civil(jde: f64) -> (i32, u32, u32) {
    let z = (jde + 0.5).floor() as i64;
    let a = if z >= 2299161 {
        let alpha = ((z as f64 - 1867216.25) / 36524.25).floor() as i64;
        z + 1 + alpha - alpha / 4
    } else {
        z
    };
    let b = a + 1524;
    let c = ((b as f64 - 122.1) / 365.25).floor() as i64;
    let d = (365.25 * c as f64).floor() as i64;
    let e = ((b - d) as f64 / 30.6001).floor() as i64;
    let day = (b - d - (30.6001 * e as f64).floor() as i64) as u32;
    let month = if e < 14 { e - 1 } else { e - 13 } as u32;
    let year = if month > 2 { c - 4716 } else { c - 4715 } as i32;
    (year, month, day)
}

/// All festivals of a Gregorian year as (month, day) in the
/// ephemeris-time civil frame — accurate enough that the local-time
/// interpretation at runtime is the only remaining step.
pub fn festivals_of_year(year: i32) -> Vec<(u32, u32, Festival)> {
    use Festival::*;
    let mut v = vec![
        (10, 31, Winternights),
        (8, 1, Freyfaxi),
    ];
    for (which, fest) in [(0, Ostara), (1, Midsummer), (2, HarvestEquinox), (3, Jol)] {
        let (_, m, d) = jde_to_civil(solstice_jde(year, which));
        v.push((m, d, fest));
    }
    v
}

/// Serial day count for a Gregorian civil date — the Hinnant
/// algorithm, proleptic calendar. Serial arithmetic is what makes
/// the Jól tide's year-boundary crossing a non-problem: 1 January
/// is simply one more than 31 December, in any year.
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;                          // [0, 399]
    let mp = ((m as i64) + 9) % 12;                   // Mar=0..Feb=11
    let doy = (153 * mp + 2) / 5 + (d as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// A festival tide — festivals are spans, not days: Jól is the
/// twelve nights from midwinter to the year's turn, Winternights
/// the three nights of the old vetrnætr. `day` is 1-based inside
/// the tide, `days` its full length, so a consumer can tell the
/// first night from the last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tide {
    pub festival: Festival,
    /// 1-based day within the tide.
    pub day: u32,
    /// Total length of the tide in days.
    pub days: u32,
}

/// Length of a fixed festival tide in days. Sources, honestly
/// labelled: Winternights follows the three nights of the old
/// Norse vetrnætr (kept at its modern 31 Oct start, which is
/// itself reconstructed practice, not saga dating). The quarter
/// days and Freyfaxi have no attested span: one day each. Jól is
/// not here — its length depends on the moving solstice.
fn tide_len(f: Festival) -> u32 {
    match f {
        Festival::Jol => unreachable!(),
        Festival::Winternights => 3,
        _ => 1,
    }
}

/// Start day and length of every tide touching `year`, as serial
/// (start, len, festival) triples. Jól needs special care twice
/// over: its length is whatever the astronomically moving solstice
/// leaves until 1 January, and the tide begun last December spills
/// into this January — so both years' tides are candidates.
fn tides_touching(year: i32) -> Vec<(i64, u32, Festival)> {
    let mut out = Vec::new();
    let fixed = [
        (10u32, 31u32, Festival::Winternights),
        (8, 1, Festival::Freyfaxi),
        (4, 19, Festival::Sigrblot),
        (1, 20, Festival::Thorrablot),
        (2, 2, Festival::Disting),
    ];
    for (m, d, f) in fixed {
        out.push((days_from_civil(year, m, d), tide_len(f), f));
    }
    for (which, fest) in [
        (0usize, Festival::Ostara),
        (1, Festival::Midsummer),
        (2, Festival::HarvestEquinox),
    ] {
        let (_, m, d) = jde_to_civil(solstice_jde(year, which));
        out.push((days_from_civil(year, m, d), 1, fest));
    }
    // Jól of the previous December reaches into this January;
    // Jól of this December starts inside this year. Both count.
    for y in [year - 1, year] {
        let (_, m, d) = jde_to_civil(solstice_jde(y, 3));
        let start = days_from_civil(y, m, d);
        // Ends on 1 January inclusive — the night's length is the
        // solstice's distance to the year's turn plus that day.
        let end = days_from_civil(y + 1, 1, 1);
        out.push((start, (end - start + 1) as u32, Festival::Jol));
    }
    out
}

/// Which festival tide holds the given local date, if any — and
/// which day of the tide it is. `y/m/d` are the LOCAL civil date:
/// consumers pass their timezone-adjusted day, because a solstice
/// at 23:00 UTC is already tomorrow in Tokyo.
pub fn tide_on(year: i32, month: u32, day: u32) -> Option<Tide> {
    let today = days_from_civil(year, month, day);
    tides_touching(year)
        .into_iter()
        .find(|(start, len, _)| today >= *start && today < start + *len as i64)
        .map(|(start, len, festival)| Tide {
            festival,
            day: (today - start) as u32 + 1,
            days: len,
        })
}

/// Which festival falls on the given local date, if any. True for
/// EVERY day of the festival's tide — the snow of Jól does not
/// melt after the first night. Consumers needing the position
/// inside the tide use `tide_on`.
pub fn festival_on(year: i32, month: u32, day: u32) -> Option<Festival> {
    tide_on(year, month, day).map(|t| t.festival)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Published UTC civil dates of the events (timeanddate / NASA):
    // the ephemeris-frame civil date must match these within the
    // same day, since ΔT is barely a minute in this era.
    fn dec_solstice_day(year: i32) -> u32 {
        let (_, m, d) = jde_to_civil(solstice_jde(year, 3));
        assert_eq!(m, 12);
        d
    }

    #[test]
    fn winter_solstice_matches_published_dates() {
        // 21 Dec for 2024, 2025, 2026; 21 Dec 2020; 22 Dec 2019/2023.
        assert_eq!(dec_solstice_day(2025), 21);
        assert_eq!(dec_solstice_day(2026), 21);
        assert_eq!(dec_solstice_day(2024), 21);
        assert_eq!(dec_solstice_day(2020), 21);
        assert_eq!(dec_solstice_day(2019), 22);
        assert_eq!(dec_solstice_day(2023), 22);
    }

    #[test]
    fn march_equinox_matches_published_dates() {
        let d = |y| { let (_, _, dd) = jde_to_civil(solstice_jde(y, 0)); dd };
        assert_eq!(d(2025), 20);
        assert_eq!(d(2026), 20);
        assert_eq!(d(2024), 20);
        assert_eq!(d(2021), 20);
    }

    #[test]
    fn june_solstice_matches_published_dates() {
        let d = |y| { let (_, _, dd) = jde_to_civil(solstice_jde(y, 1)); dd };
        // 2025: 21 June 02:42 UTC — American time zones were still
        // on the 20th that evening, which is why US sources say
        // "June 20"; UTC and Europe had the 21st, and so do we.
        assert_eq!(d(2025), 21);
        assert_eq!(d(2024), 20);
        assert_eq!(d(2026), 21);
    }

    #[test]
    fn festival_lookup_finds_jol_and_fixed_dates() {
        assert_eq!(festival_on(2026, 12, 21), Some(Festival::Jol));
        assert_eq!(festival_on(2026, 10, 31), Some(Festival::Winternights));
        assert_eq!(festival_on(2026, 8, 1), Some(Festival::Freyfaxi));
        assert_eq!(festival_on(2026, 12, 20), None);
        assert_eq!(festival_on(2026, 7, 15), None);
    }

    #[test]
    fn jol_tide_runs_solstice_to_new_year() {
        // 2026: solstice 21 Dec — the tide holds twelve nights,
        // 21 Dec … 1 Jan, and crosses the year boundary.
        let t = tide_on(2026, 12, 21).unwrap();
        assert_eq!((t.festival, t.day, t.days), (Festival::Jol, 1, 12));
        let t = tide_on(2026, 12, 31).unwrap();
        assert_eq!((t.festival, t.day), (Festival::Jol, 11));
        let t = tide_on(2027, 1, 1).unwrap();
        assert_eq!((t.festival, t.day, t.days), (Festival::Jol, 12, 12));
        // The morning after: silence again until the next festival.
        assert_eq!(tide_on(2027, 1, 2), None);
        assert_eq!(tide_on(2026, 12, 20), None);
    }

    #[test]
    fn winternights_last_three_nights() {
        let t = tide_on(2026, 10, 31).unwrap();
        assert_eq!((t.festival, t.day, t.days), (Festival::Winternights, 1, 3));
        assert_eq!(tide_on(2026, 11, 1).unwrap().day, 2);
        assert_eq!(tide_on(2026, 11, 2).unwrap().day, 3);
        assert_eq!(tide_on(2026, 11, 3), None);
    }

    #[test]
    fn quarter_days_stay_single_days() {
        let t = tide_on(2026, 8, 1).unwrap();
        assert_eq!((t.festival, t.days), (Festival::Freyfaxi, 1));
        assert_eq!(tide_on(2026, 8, 2), None);
    }

    #[test]
    fn day_count_arithmetic_is_sound() {
        let a = days_from_civil(2026, 12, 31);
        let b = days_from_civil(2027, 1, 1);
        assert_eq!(b - a, 1);
        assert_eq!(days_from_civil(2027, 1, 1) - days_from_civil(2026, 1, 1), 365);
    }
}
