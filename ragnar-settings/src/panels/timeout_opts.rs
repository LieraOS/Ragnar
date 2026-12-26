// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — truthful timeout option lists
//
// Helpers that keep a timeout dropdown in sync with the value
// actually stored in GSettings. The canned entries cannot cover
// every value a schema default or a manual gsettings call may
// produce — the battery-suspend schema default of 1200s is the
// prime example. Without these helpers the dropdown silently sat
// on index 0 ("Never"), displaying the opposite of the real
// setting AND swallowing clicks on "Never", because a selection
// change signal only fires when the index actually moves.

/// Human-readable label for a timeout in seconds — used for the
/// dynamically inserted entry when the stored value matches none
/// of the canned dropdown entries.
pub fn timeout_label(secs: i64) -> String {
    use gettextrs::gettext;
    if secs % 3600 == 0 {
        let h = secs / 3600;
        let unit = if h == 1 {
            gettext("hour")
        } else {
            gettext("hours")
        };
        format!("{} {}", h, unit)
    } else if secs % 60 == 0 {
        format!("{} {}", secs / 60, gettext("minutes"))
    } else {
        format!("{} {}", secs, gettext("seconds"))
    }
}

/// Option list guaranteed to contain `cur`: when the stored value
/// is none of the canned entries, it is inserted in sorted
/// position with a generated label so the control can mirror the
/// true setting instead of lying.
pub fn opts_covering(base: &[(i64, &str)], cur: i64) -> Vec<(i64, String)> {
    let mut v: Vec<(i64, String)> = base.iter().map(|o| (o.0, o.1.to_string())).collect();
    if !v.iter().any(|o| o.0 == cur) {
        v.push((cur, timeout_label(cur)));
        v.sort_by_key(|o| o.0);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_schema_default_1200() {
        // The exact production case: battery suspend default of
        // 1200s must surface as its own entry, not as "Never".
        let base: &[(i64, &str)] = &[(0, "Never"), (900, "15 minutes"), (1800, "30 minutes")];
        let v = opts_covering(base, 1200);
        assert!(v.iter().any(|o| o.0 == 1200));
        assert_eq!(v.iter().find(|o| o.0 == 1200).unwrap().1, "20 minutes");
        // Sorted insertion: Never first, then ascending timeouts.
        assert!(v.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn leaves_matching_lists_untouched() {
        let base: &[(i64, &str)] = &[(0, "Never"), (900, "15 minutes")];
        let v = opts_covering(base, 900);
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn labels_scale() {
        assert_eq!(timeout_label(3600), "1 hour");
        assert_eq!(timeout_label(7200), "2 hours");
        assert_eq!(timeout_label(1200), "20 minutes");
        assert_eq!(timeout_label(45), "45 seconds");
    }
}
