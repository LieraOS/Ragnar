// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — currency conversion over ECB reference rates.
//
// The European Central Bank publishes official reference rates
// once per working day as a small XML file — free of charge,
// no key, no registration. Rates are cached below the XDG cache
// directory with their publication date; consent to use the
// network is the user's explicit decision and persists below
// the XDG config directory. Nothing here ever invents a number.

/// One currency's rate against the euro, straight from the ECB.
#[derive(Clone, Debug)]
pub struct Rate {
    pub code: String,
    pub per_eur: f64,
}

/// The cached rate set plus the ECB publication date.
#[derive(Clone, Debug)]
pub struct Rates {
    pub date: String,
    pub list: Vec<Rate>,
}

impl Rates {
    /// Convert `v` between two currency codes via the euro
    /// triangle — EUR itself is the implicit rate 1.
    pub fn convert(&self, v: f64, from: &str, to: &str) -> Result<f64, String> {
        let per = |code: &str| -> Result<f64, String> {
            if code == "eur" {
                return Ok(1.0);
            }
            self.list
                .iter()
                .find(|r| r.code == code)
                .map(|r| r.per_eur)
                .ok_or_else(|| format!("unknown currency '{code}'"))
        };
        let (f, t) = (per(&from.to_lowercase())?, per(&to.to_lowercase())?);
        Ok(v / f * t)
    }

    /// The currency codes the ECB currently covers, sorted.
    pub fn codes(&self) -> Vec<String> {
        let mut c: Vec<String> = self.list.iter().map(|r| r.code.clone()).collect();
        c.push("eur".into());
        c.sort();
        c
    }
}

/// Parse the ECB daily XML — a flat list of Cube elements like
/// `<Cube currency="USD" rate="1.09"/>` below a time attribute.
/// Written defensively: anything unexpected yields no entry,
/// never a wrong one.
pub fn parse_ecb(xml: &str) -> Result<Rates, String> {
    let date = xml
        .split("time='")
        .nth(1)
        .and_then(|r| r.split('\'').next())
        .ok_or("no publication date in ECB feed")?
        .to_string();
    let mut list = Vec::new();
    for part in xml.split("currency='").skip(1) {
        let Some(code) = part.split('\'').next() else { continue };
        let Some(rate) = part
            .split("rate='")
            .nth(1)
            .and_then(|r| r.split('\'').next())
            .and_then(|r| r.parse::<f64>().ok())
        else {
            continue;
        };
        list.push(Rate {
            code: code.to_lowercase(),
            per_eur: rate,
        });
    }
    if list.is_empty() {
        return Err("no rates in ECB feed".into());
    }
    Ok(Rates { date, list })
}

/// Serialize for the cache file — one line header, then code=rate.
pub fn serialize(r: &Rates) -> String {
    let mut s = format!("date={}\n", r.date);
    for rate in &r.list {
        s.push_str(&format!("{}={}\n", rate.code, rate.per_eur));
    }
    s
}

/// Read a cached serialization; junk lines are skipped.
pub fn deserialize(text: &str) -> Option<Rates> {
    let mut date = None;
    let mut list = Vec::new();
    for line in text.lines() {
        if let Some(d) = line.strip_prefix("date=") {
            date = Some(d.to_string());
        } else if let Some((c, r)) = line.split_once('=') {
            if let Ok(per_eur) = r.parse::<f64>() {
                list.push(Rate {
                    code: c.to_string(),
                    per_eur,
                });
            }
        }
    }
    match (date, list.is_empty()) {
        (Some(d), false) => Some(Rates { date: d, list }),
        _ => None,
    }
}

fn cache_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache"))
        })?;
    Some(base.join("ragnar-calc").join("ecb-rates"))
}

/// Load cached rates regardless of age — freshness is the
/// caller's judgement, never hidden here.
pub fn load_cache() -> Option<Rates> {
    let text = std::fs::read_to_string(cache_path()?).ok()?;
    deserialize(&text)
}

/// Persist freshly fetched rates — best effort.
pub fn save_cache(r: &Rates) {
    if let Some(p) = cache_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, serialize(r));
    }
}

/// True when the cache dates from today — the ECB publishes once
/// daily, so a same-day cache never justifies a network call.
pub fn fresh_today(r: &Rates) -> bool {
    let today = std::process::Command::new("date")
        .arg("+%Y-%m-%d")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    r.date == today
}

/// Consent state — persisted across sessions only for "always".
#[derive(Clone, Copy, PartialEq)]
pub enum Consent {
    Undecided,
    Always,
    ThisTime,
    Never,
}

fn consent_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    Some(base.join("ragnar-calc").join("currency-consent"))
}

pub fn load_consent() -> Consent {
    let Some(p) = consent_path() else {
        return Consent::Undecided;
    };
    match std::fs::read_to_string(p).ok().as_deref().map(str::trim) {
        Some("always") => Consent::Always,
        Some("never") => Consent::Never,
        _ => Consent::Undecided,
    }
}

pub fn save_consent(c: Consent) {
    let text = match c {
        Consent::Always => "always",
        Consent::Never => "never",
        _ => return,
    };
    if let Some(p) = consent_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, text);
    }
}

/// The ECB daily feed — documented, official, free.
pub const ECB_URL: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";

/// Fetch synchronously through curl — meant for a worker thread,
/// never the GTK main loop. curl is a base component of every
/// LieraOS installation, so no new dependency enters the system.
pub fn fetch() -> Result<Rates, String> {
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "10", ECB_URL])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("fetch failed".into());
    }
    let xml = String::from_utf8_lossy(&out.stdout).to_string();
    let r = parse_ecb(&xml)?;
    save_cache(&r);
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<gesmes:Envelope><gesmes:subject>Reference rates</gesmes:subject>
<Cube><Cube time='2026-12-04'>
<Cube currency='USD' rate='1.09'/>
<Cube currency='NOK' rate='11.69'/>
<Cube currency='JPY' rate='170.5'/>
</Cube></Cube></gesmes:Envelope>"#;

    #[test]
    fn parses_and_converts() {
        let r = parse_ecb(SAMPLE).unwrap();
        assert_eq!(r.date, "2026-12-04");
        // 599 usd in nok: 599/1.09*11.69
        let v = r.convert(599.0, "usd", "nok").unwrap();
        assert!((v - 6424.05).abs() < 0.5);
        // euro identity
        assert!((r.convert(100.0, "eur", "usd").unwrap() - 109.0).abs() < 1e-6);
        // roundtrip serialization
        let back = deserialize(&serialize(&r)).unwrap();
        assert_eq!(back.list.len(), r.list.len());
        assert!(r.convert(1.0, "usd", "xyz").is_err());
    }
}
