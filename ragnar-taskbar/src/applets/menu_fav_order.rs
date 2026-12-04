// Copyright (C) Jörg Schröder
// Favorite ordering — pure list operations behind the favorites
// drag & drop. Kept free of GTK so the placement rules are testable
// without a display: moving within the list and inserting a fresh
// app from the app list both go through `place_relative`.

/// Move `dragged` directly before or after `target`. The dragged id
/// is removed first, so the target index is computed in the shortened
/// list. Dropping an id onto itself, or onto an unknown target, leaves
/// the list unchanged except that a known `dragged` is moved to the end.
pub fn place_relative(ids: &mut Vec<String>, dragged: &str, target: &str, after: bool) {
    if dragged == target {
        return;
    }
    ids.retain(|x| x != dragged);
    let pos = ids.iter().position(|x| x == target).unwrap_or(ids.len());
    ids.insert(if after { pos + 1 } else { pos }, dragged.to_string());
}

#[cfg(test)]
mod tests {
    use super::place_relative;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn moves_within_list_before_target() {
        let mut ids = v(&["a", "b", "c", "d"]);
        place_relative(&mut ids, "d", "a", false);
        assert_eq!(ids, v(&["d", "a", "b", "c"]));
    }

    #[test]
    fn moves_within_list_after_target() {
        let mut ids = v(&["a", "b", "c", "d"]);
        place_relative(&mut ids, "a", "c", true);
        assert_eq!(ids, v(&["b", "c", "a", "d"]));
    }

    #[test]
    fn inserts_new_app_at_exact_position() {
        let mut ids = v(&["a", "b"]);
        place_relative(&mut ids, "x", "b", false);
        assert_eq!(ids, v(&["a", "x", "b"]));
    }

    #[test]
    fn self_drop_is_noop() {
        let mut ids = v(&["a", "b"]);
        place_relative(&mut ids, "a", "a", true);
        assert_eq!(ids, v(&["a", "b"]));
    }
}
