//! Hierarchical archive tree — lazy and collapsible.
//!
//! Only expanded branches exist as rows: archives like kernel
//! sources carry thousands of directories, so materializing every
//! folder would bury both the user and the UI. A closed branch is
//! a single row with a chevron; opening it reveals exactly one
//! level. The expanded set survives rebuilds, so navigation keeps
//! the user's careful unfolding intact.

use crate::backend::entries::Entry;
use crate::i18n::tr;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Everything the tree needs in one place — rows carry only
/// clones of this, never the entries themselves.
pub struct Sidebar {
    pub widget: gtk4::ScrolledWindow,
    pub list: gtk4::ListBox,
    /// Paths of branches the user opened — the only state that
    /// decides what a rebuild renders.
    pub expanded: RefCell<BTreeSet<String>>,
    /// The folder currently shown in the content view — drawn
    /// highlighted so the tree mirrors the navigation truth.
    pub current: RefCell<String>,
    /// Directory index built ONCE per archive: parent path maps
    /// to its direct subfolders as (full path, plain name), sorted.
    /// Without it every tree rebuild rescaned all entries per
    /// visible row — with a kernel source that meant hundreds of
    /// millions of string comparisons per click, which is exactly
    /// the "freeze" a user sees: not infinite, just unbearable.
    pub index: RefCell<std::collections::HashMap<String, Vec<(String, String)>>>,
}

/// Build the whole directory index in a single pass over the
/// entries — cost is entries times path depth, once per archive,
/// instead of entries times visible rows per click forever.
pub fn build_index(entries: &[Entry]) -> std::collections::HashMap<String, Vec<(String, String)>> {
    use std::collections::{BTreeSet, HashMap};
    let mut map: HashMap<String, BTreeSet<(String, String)>> = HashMap::new();
    for e in entries {
        let path = e.path.trim_end_matches('/');
        // Every ancestor folder of this entry is a child of its
        // own parent — register the whole chain, deduped by set.
        let parts: Vec<&str> = path.split('/').collect();
        for i in 1..parts.len() {
            let parent = parts[..i - 1].join("/");
            let full = parts[..i].join("/");
            let name = parts[i - 1].to_string();
            map.entry(parent).or_default().insert((full, name));
        }
    }
    map.into_iter()
        .map(|(k, set)| (k, set.into_iter().collect()))
        .collect()
}

/// One sidebar row: chevron for branches with subfolders, folder
/// icon, the plain name, indented by depth.
fn make_row(path: &str, name: &str, depth: usize, has_children: bool, open: bool) -> gtk4::ListBoxRow {
    let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    row_box.set_margin_start((depth as i32) * 14 + 4);
    row_box.set_margin_top(2);
    row_box.set_margin_bottom(2);
    if has_children {
        let arrow = gtk4::Label::new(Some(if open { "▾" } else { "▸" }));
        arrow.set_width_chars(2);
        row_box.append(&arrow);
    } else {
        let spacer = gtk4::Label::new(None);
        spacer.set_width_chars(2);
        row_box.append(&spacer);
    }
    let icon = gtk4::Image::from_icon_name("folder-symbolic");
    row_box.append(&icon);
    let label = gtk4::Label::new(Some(name));
    label.set_xalign(0.0);
    row_box.append(&label);
    let row = gtk4::ListBoxRow::new();
    row.set_child(Some(&row_box));
    // The row's payload is the full folder path — activation reads
    // it back without guessing.
    unsafe {
        row.set_data("path", path.to_string());
    }
    row
}

/// Direct subfolders of `parent`, straight from the index —
/// constant cost per row instead of a full archive scan. The
/// third tuple field reports whether that child has folders of
/// its own, which the chevron needs.
fn children_of(
    index: &std::collections::HashMap<String, Vec<(String, String)>>,
    parent: &str,
) -> Vec<(String, String, bool)> {
    match index.get(parent) {
        Some(kids) => kids
            .iter()
            .map(|(full, name)| (full.clone(), name.clone(), index.contains_key(full)))
            .collect(),
        None => Vec::new(),
    }
}

/// Build the empty sidebar scaffold; rows arrive in `refresh`.
pub fn build() -> Rc<Sidebar> {
    let list = gtk4::ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::None);
    list.add_css_class("navigation-sidebar");
    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_child(Some(&list));
    scroll.set_min_content_width(190);
    scroll.set_vexpand(true);
    Rc::new(Sidebar {
        widget: scroll,
        list,
        expanded: RefCell::new(BTreeSet::new()),
        current: RefCell::new(String::new()),
        index: RefCell::new(std::collections::HashMap::new()),
    })
}

/// Rebuild the visible rows from the flat entries, honouring the
/// expanded set. Laziness is the whole point: a collapsed kernel
/// tree costs a handful of rows, not thousands.
pub fn refresh(sb: &Rc<Sidebar>, entries: &[Entry], current: &str) {
    *sb.current.borrow_mut() = current.to_string();
    while let Some(row) = sb.list.row_at_index(0) {
        sb.list.remove(&row);
    }
    // The archive root itself is the first row — always present.
    let root = make_row("", &tr("Archive root"), 0, !entries.is_empty(), true);
    if current.is_empty() {
        root.add_css_class("fulla-current");
    }
    sb.list.append(&root);
    append_level(sb, "", 0);
    sb.list.queue_draw();
}

/// Append one level of rows, descending only into expanded
/// branches — recursion depth follows the visible tree, never
/// the archive's real depth.
fn append_level(sb: &Rc<Sidebar>, parent: &str, depth: usize) {
    let kids = children_of(&sb.index.borrow(), parent);
    for (full, name, has_children) in kids {
        let open = sb.expanded.borrow().contains(&full);
        let row = make_row(&full, &name, depth, has_children, open);
        if *sb.current.borrow() == full {
            row.add_css_class("fulla-current");
        }
        sb.list.append(&row);
        if open {
            append_level(sb, &full, depth + 1);
        }
    }
}

/// Read back the folder path a row stands for.
pub fn row_path(row: &gtk4::ListBoxRow) -> String {
    unsafe { row.data::<String>("path").map(|p| p.as_ref().clone()).unwrap_or_default() }
}
