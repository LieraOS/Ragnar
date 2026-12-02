// Copyright (C) Jörg Schröder
//! Regulatory-domain inspection for connect diagnostics.
//!
//! The kernel's wireless regulatory domain decides which channels a
//! card may TRANSMIT on. Receiving beacons is always legal, so scan
//! results list networks the card can never associate with: on the
//! unset world domain (`00`) channels 12/13 and everything at 5 GHz
//! are passive-scan-only. A connect there fails no matter how correct
//! the passphrase is — the most confusing possible failure, because
//! nothing about it points at the real cause.
//!
//! This module parses `iw reg get` and answers one question: may the
//! card initiate radiation on a given frequency right now? The answer
//! augments connect-failure errors with the actual reason.

use std::process::Command;

/// True when the current regulatory domain forbids initiating
/// radiation on `freq_mhz` — passive-scan-only / no-IR bands.
///
/// `None` means the answer is unknown (no wireless phy, `iw` missing
/// or unparsable output); callers must not misreport that as either
/// verdict.
pub fn transmit_restricted(freq_mhz: u16) -> Option<bool> {
    let output = Command::new("iw").args(["reg", "get"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(band_restricted(&text, freq_mhz))
}

/// Current ISO country of the global regulatory domain, uppercased —
/// `00` is the unset world domain. `None` when unknown.
pub fn country() -> Option<String> {
    let output = Command::new("iw").args(["reg", "get"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_country(&text)
}

/// Hint sentence for a failed connect on `freq_mhz`, or `None` when
/// the regulatory domain does not explain the failure. Only speaks
/// up when the band is positively transmit-restricted — a wrong
/// passphrase must never be masked by a regulatory red herring.
pub fn connect_hint(freq_mhz: u16) -> Option<String> {
    if freq_mhz == 0 || transmit_restricted(freq_mhz) != Some(true) {
        return None;
    }
    let land = country().unwrap_or_else(|| "00".into());
    Some(format!(
        "the {freq_mhz} MHz band is transmit-restricted in the current \
         regulatory domain ('{land}') — the card may receive there but \
         not associate, so no password can ever succeed on this network"
    ))
}

/// First `country XX:` line in `iw reg get` output.
fn parse_country(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("country ") {
            return rest.split(':').next().map(str::to_owned);
        }
    }
    None
}

/// Core parser: walk the band lines `(start - end @ width), (...), flags`
/// and check whether the band containing `freq_mhz` carries a transmit
/// restriction. Bands are listed most-specific last on multi-block
/// phys, so the LAST matching band wins.
///
/// Restriction flags in the wild: `PASSIVE-SCAN` (current kernels) and
/// `NO-IR` (older printouts) — both mean "receive yes, initiate no".
fn band_restricted(text: &str, freq_mhz: u16) -> bool {
    let mut restricted = false;
    let mut matched = false;
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('(') {
            continue;
        }
        let Some((start, end)) = parse_band_span(line) else {
            continue;
        };
        if freq_mhz < start || freq_mhz > end {
            continue;
        }
        matched = true;
        restricted = line.contains("PASSIVE-SCAN") || line.contains("NO-IR");
    }
    // No matching band at all: outside every listed range the card
    // cannot operate either — treat as restricted rather than free.
    if matched {
        restricted
    } else {
        true
    }
}

/// Parse the `(2402 - 2482 @ 40)` span at the start of a band line.
fn parse_band_span(line: &str) -> Option<(u16, u16)> {
    let inner = line.strip_prefix('(')?;
    let mut parts = inner.split_whitespace();
    let start: u16 = parts.next()?.parse().ok()?;
    if parts.next()? != "-" {
        return None;
    }
    let end: u16 = parts.next()?.parse().ok()?;
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real shape of the unset world domain on a 6.x kernel — 2.4 GHz
    /// low channels free, 12/13 and all of 5 GHz passive-only.
    const WORLD: &str = "\
global
country 00: DFS-UNSET
\t(2402 - 2472 @ 40), (6, 20), (N/A)
\t(2457 - 2482 @ 20), (6, 20), (N/A), AUTO-BW, PASSIVE-SCAN
\t(2474 - 2494 @ 20), (6, 20), (N/A), NO-OFDM, PASSIVE-SCAN
\t(5170 - 5250 @ 80), (6, 20), (N/A), AUTO-BW, PASSIVE-SCAN
\t(5250 - 5330 @ 80), (6, 20), (N/A), AUTO-BW, DFS, PASSIVE-SCAN
\t(5490 - 5730 @ 160), (6, 20), (0 ms), DFS, PASSIVE-SCAN
\t(5735 - 5835 @ 80), (6, 20), (N/A), PASSIVE-SCAN
\t(57240 - 63720 @ 2160), (N/A, 0), (N/A)
";

    /// German ETSI domain — all bands the user could legally hit
    /// transmit-capable (DFS is radar-sharing, not a send ban).
    const DE: &str = "\
global
country DE: DFS-ETSI
\t(2402 - 2482 @ 40), (N/A, 20), (N/A)
\t(5170 - 5250 @ 80), (N/A, 20), (N/A), AUTO-BW
\t(5250 - 5330 @ 80), (N/A, 20), (N/A), DFS, AUTO-BW
\t(5490 - 5710 @ 160), (N/A, 27), (N/A), DFS
";

    #[test]
    fn world_domain_restricts_ch13_and_5ghz() {
        // Channel 1/6 (2412/2437 MHz): free even in the world domain.
        assert!(!band_restricted(WORLD, 2412));
        assert!(!band_restricted(WORLD, 2437));
        // Channels 12/13 (2467/2472 MHz): passive-scan-only.
        assert!(band_restricted(WORLD, 2467));
        assert!(band_restricted(WORLD, 2472));
        // 5 GHz: entirely passive on the world domain.
        assert!(band_restricted(WORLD, 5180));
        assert!(band_restricted(WORLD, 5500));
        assert!(band_restricted(WORLD, 5785));
    }

    #[test]
    fn de_domain_allows_german_channels() {
        assert!(!band_restricted(DE, 2412));
        assert!(!band_restricted(DE, 2472));
        assert!(!band_restricted(DE, 5180));
        assert!(!band_restricted(DE, 5500));
    }

    #[test]
    fn frequency_outside_all_bands_is_restricted() {
        // 2484 MHz (channel 14, Japan-only) is in no listed band.
        assert!(band_restricted(WORLD, 2484));
    }

    #[test]
    fn country_line_parsed() {
        assert_eq!(parse_country(WORLD).as_deref(), Some("00"));
        assert_eq!(parse_country(DE).as_deref(), Some("DE"));
        assert_eq!(parse_country("no output"), None);
    }
}
