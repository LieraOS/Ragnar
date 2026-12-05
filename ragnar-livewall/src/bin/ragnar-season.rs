//! ragnar-season — manual control of the seasonal wallpaper effect layer.
//!
//! Writes `[seasonal] override=<token>` into livewall-effects.ini. The
//! running ragnar-livewall hot-reloads the file within about a second,
//! so the effect appears without restart and without a black flash.
//! `clear` removes the key and hands control back to the calendar.
//! Unknown keys, foreign sections and their order are preserved.

use std::path::PathBuf;

const EVENTS: &[(&str, &str)] = &[
    ("jol", "snow over the whole image"),
    ("midsummer", "fireflies"),
    ("winternights", "dense mist"),
    ("harvest", "rain"),
    ("ostara", "light rain"),
    ("freyfaxi", "warm fireflies"),
];

fn ini_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let mut p = PathBuf::from(std::env::var("HOME").unwrap_or_default());
            p.push(".config");
            p
        });
    base.join("ragnar-settings").join("livewall-effects.ini")
}

/// Set or remove the override key inside the [seasonal] section,
/// creating the section when absent. Every line the tool does not
/// own passes through untouched.
fn apply(text: &str, token: Option<&str>) -> String {
    let mut out = String::new();
    let mut in_seasonal = false;
    let mut have_section = false;
    let mut written = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            // Leaving the section: flush a pending write first.
            if in_seasonal && !written {
                if let Some(tok) = token {
                    out.push_str(&format!("override={}\n", tok));
                }
                written = true;
            }
            in_seasonal = t.trim_matches(|c| c == '[' || c == ']') == "seasonal";
            have_section |= in_seasonal;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_seasonal && t.starts_with("override") {
            // Replace exactly once; drop duplicates of our own key.
            if !written {
                if let Some(tok) = token {
                    out.push_str(&format!("override={}\n", tok));
                }
                written = true;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    // File ended inside the section, or there was none at all.
    if in_seasonal && !written {
        if let Some(tok) = token {
            out.push_str(&format!("override={}\n", tok));
        }
        written = true;
    }
    if !have_section {
        if let Some(tok) = token {
            out.push_str(&format!("[seasonal]\noverride={}\n", tok));
        }
    }
    out
}

fn usage() -> ! {
    eprintln!("usage: ragnar-season <event|off|clear>");
    for (name, what) in EVENTS {
        eprintln!("  {:<12} {}", name, what);
    }
    eprintln!("  off          suppress the seasonal layer entirely");
    eprintln!("  clear        hand control back to the calendar");
    std::process::exit(2);
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_else(|| usage());
    let token = match arg.as_str() {
        "clear" => None,
        "off" => Some("off"),
        name if EVENTS.iter().any(|(n, _)| *n == name) => Some(name),
        _ => usage(),
    };
    let path = ini_path();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let out = apply(&text, token);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, out) {
        eprintln!("ragnar-season: cannot write {}: {e}", path.display());
        std::process::exit(1);
    }
    match token {
        None => println!("seasonal override cleared — the calendar decides again"),
        Some("off") => println!("seasonal layer suppressed until 'ragnar-season clear'"),
        Some(tok) => println!("seasonal override pinned to '{tok}' — live within a second"),
    }
}
