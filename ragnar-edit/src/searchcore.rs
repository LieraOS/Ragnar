//! Ragnar Edit — GPL-3.0-or-later, Copyright (C) 2026 Jörg Schröder
//!
//! Unicode-correct search core — pure logic, no GTK, fully tested.
//!
//! The old engine lowercased the whole text and indexed it by
//! bytes: offsets drifted (Unicode case mapping changes lengths)
//! and a whole-word miss in front of an umlaut sliced mid-sequence
//! and panicked the editor. This core walks the ORIGINAL string
//! by char indices and compares case-insensitively per character,
//! so every reported position is a valid char boundary in the
//! original text — always, no matter the script.

/// One match as half-open char range into the original text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub start: usize,
    pub end: usize,
}

/// Case-insensitive char equality — per-char simple folding,
/// the same semantics editors have shipped for decades.
fn ch_eq(a: char, b: char, case: bool) -> bool {
    if case {
        a == b
    } else {
        a.to_lowercase().next() == b.to_lowercase().next()
    }
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// All matches of `needle` in `hay`, char positions into the
/// original text. Empty needle yields nothing. Whole-word refuses
/// matches glued to identifier characters.
pub fn find_all(hay: &str, needle: &str, case: bool, word: bool) -> Vec<Hit> {
    let hc: Vec<char> = hay.chars().collect();
    let nc: Vec<char> = needle.chars().collect();
    if nc.is_empty() || hc.len() < nc.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + nc.len() <= hc.len() {
        let hit = (0..nc.len()).all(|k| ch_eq(hc[i + k], nc[k], case));
        if hit {
            let wordy = word
                && ((i > 0 && ident(hc[i - 1]))
                    || (i + nc.len() < hc.len() && ident(hc[i + nc.len()])));
            if !wordy {
                out.push(Hit {
                    start: i,
                    end: i + nc.len(),
                });
                // Non-overlapping continuation, like every editor.
                i += nc.len();
                continue;
            }
        }
        i += 1;
    }
    out
}

/// The next match at or after `from` (wrapping), for incremental
/// stepping through a document — Find-next needs no full list.

/// Replace every match, returning the new text — positions come
/// from find_all, so what you saw tagged is what gets replaced.
pub fn replace_all(hay: &str, needle: &str, repl: &str, case: bool, word: bool) -> (String, usize) {
    let hc: Vec<char> = hay.chars().collect();
    let hits = find_all(hay, needle, case, word);
    if hits.is_empty() {
        return (hay.to_string(), 0);
    }
    let rc: Vec<char> = repl.chars().collect();
    let mut out: Vec<char> = Vec::new();
    let mut cur = 0usize;
    for h in &hits {
        out.extend_from_slice(&hc[cur..h.start]);
        out.extend_from_slice(&rc);
        cur = h.end;
    }
    out.extend_from_slice(&hc[cur..]);
    (out.iter().collect(), hits.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_basics() {
        let h = find_all("miller miller", "miller", true, false);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0], Hit { start: 0, end: 6 });
    }

    #[test]
    fn umlaut_positions_are_exact() {
        // Multibyte text: positions must be char offsets into the
        // original — the old engine panicked or drifted here.
        // "mün" lives in "München" only — "Müller" has no such run.
        let h = find_all("Müller wohnt in München münster", "mün", false, false);
        assert_eq!(h.len(), 2);
        let chars: Vec<char> = "Müller wohnt in München münster".chars().collect();
        assert_eq!(&chars[h[0].start..h[0].end], &['M', 'ü', 'n']);
        assert_eq!(&chars[h[1].start..h[1].end], &['m', 'ü', 'n']);
    }

    #[test]
    fn whole_word_never_panics_on_multibyte() {
        // The historical crash: whole-word miss before an umlaut.
        let h = find_all("müller müller", "muller", false, true);
        assert_eq!(h.len(), 0);
        let h2 = find_all("größe größe", "größe", true, true);
        assert_eq!(h2.len(), 2);
        // word glued to ident chars is refused
        assert_eq!(find_all("catcat", "cat", true, true).len(), 0);
    }

    #[test]
    fn casefold_positions_stable() {
        // Unicode case expansion (ẞ/İ) must not shift positions.
        let h = find_all("İstanbul straße", "stanbul", false, false);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].start, 1);
    }

    #[test]
    fn replacement_matches_tagged_positions() {
        let (out, n) = replace_all("eins zwei eins", "eins", "drei", true, false);
        assert_eq!(n, 2);
        assert_eq!(out, "drei zwei drei");
        let (out2, _) = replace_all("Müller", "müller", "Schmidt", false, false);
        assert_eq!(out2, "Schmidt");
    }


}
