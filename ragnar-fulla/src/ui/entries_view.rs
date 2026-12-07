// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! The archive content list: entries of the current in-archive
//! folder as a column-aligned table — directories first, then
//! files, both name-sorted. Zip files rarely carry explicit
//! directory entries, so the view synthesizes folders from the
//! paths themselves: a file "sub/zwei.txt" means folder "sub"
//! exists, entry or not. Column alignment comes from shared
//! horizontal size groups joining header and rows into one table.

use crate::backend::entries::{self, Entry};
use crate::i18n::tr;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

/// The view object with its widgets and the visible row set.
pub struct EntriesView {
    pub widget: gtk4::ScrolledWindow,
    pub list: gtk4::ListBox,
    /// Archive paths of the displayed rows in row order —
    /// selection indices translate through this. Synthetic
    /// folders appear with a trailing slash.
    pub rows: Rc<RefCell<Vec<String>>>,
    /// The shared width groups that keep every row aligned
    /// under the column captions.
    groups: ColumnGroups,
}

/// One horizontal size group per data column — the mechanism
/// that turns independent row boxes into a visual table.
struct ColumnGroups {
    name: gtk4::SizeGroup,
    size: gtk4::SizeGroup,
    packed: gtk4::SizeGroup,
    modified: gtk4::SizeGroup,
}

/// Direct children of `folder`, synthesizing implicit directories.
/// `folder` is "" for the root and carries no trailing slash.
pub fn children_of(all: &[Entry], folder: &str) -> Vec<Entry> {
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    let mut direct: Vec<Entry> = Vec::new();
    let mut implicit_dirs: BTreeSet<String> = BTreeSet::new();
    for e in all {
        let path = e.path.trim_end_matches('/');
        if !prefix.is_empty() && !path.starts_with(&prefix) {
            continue;
        }
        if path == folder {
            continue;
        }
        let rest = &path[prefix.len()..];
        if rest.is_empty() {
            continue;
        }
        if rest.contains('/') {
            let first = rest.split('/').next().unwrap_or("");
            implicit_dirs.insert(format!("{prefix}{first}"));
        } else {
            direct.push(e.clone());
        }
    }
    let explicit: BTreeSet<String> = direct
        .iter()
        .filter(|e| e.is_dir)
        .map(|e| e.path.trim_end_matches('/').to_string())
        .collect();
    let mut out = direct;
    for dir in implicit_dirs {
        if !explicit.contains(&dir) {
            out.push(Entry {
                path: format!("{dir}/"),
                is_dir: true,
                size: 0,
                packed: 0,
                modified: String::new(),
                encrypted: false,
                method: String::new(),
            });
        }
    }
    out.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
    });
    out
}

/// Human-readable byte size — one decimal, binary units.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Build the empty view widget — caption row above the list,
/// both sharing the size groups so rows align under captions.
pub fn build() -> EntriesView {
    let list = gtk4::ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::Multiple);
    list.set_activate_on_single_click(false);

    let groups = ColumnGroups {
        name: gtk4::SizeGroup::new(gtk4::SizeGroupMode::Horizontal),
        size: gtk4::SizeGroup::new(gtk4::SizeGroupMode::Horizontal),
        packed: gtk4::SizeGroup::new(gtk4::SizeGroupMode::Horizontal),
        modified: gtk4::SizeGroup::new(gtk4::SizeGroupMode::Horizontal),
    };

    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    header.set_margin_top(6);
    header.set_margin_bottom(6);
    header.set_margin_start(12);
    header.set_margin_end(12);
    // Invisible icon placeholder keeps captions aligned with rows,
    // where the real icon sits in front of the name.
    let icon_pad = gtk4::Image::from_icon_name("folder-symbolic");
    icon_pad.set_opacity(0.0);
    header.append(&icon_pad);
    for (text, group) in [
        (tr("Name"), &groups.name),
        (tr("Size"), &groups.size),
        (tr("Packed"), &groups.packed),
        (tr("Modified"), &groups.modified),
    ] {
        let l = gtk4::Label::new(Some(&text));
        l.set_xalign(0.0);
        l.add_css_class("dim-label");
        group.add_widget(&l);
        header.append(&l);
    }

    let inner = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    inner.append(&header);
    inner.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
    inner.append(&list);
    let scroll = gtk4::ScrolledWindow::builder()
        .child(&inner)
        .vexpand(true)
        .build();
    EntriesView {
        widget: scroll,
        list,
        rows: Rc::new(RefCell::new(Vec::new())),
        groups,
    }
}

/// Themed icon for a file name — derived from the real content
/// type guess, so an image looks like an image and a document
/// like a document, never one grey blob for everything.
pub fn file_icon(name: &str) -> gtk4::Image {
    let (ctype, _) = gtk4::gio::content_type_guess(Some(name), &[] as &[u8]);
    let icon = gtk4::gio::content_type_get_icon(&ctype);
    if let Some(themed) = icon.downcast_ref::<gtk4::gio::ThemedIcon>() {
        if let Some(first) = themed.names().first() {
            return gtk4::Image::from_icon_name(first.as_str());
        }
    }
    gtk4::Image::from_icon_name("text-x-generic-symbolic")
}

/// Refill the list for `folder` — every row a four-column table
/// line aligned under the captions.
pub fn show_folder(view: &EntriesView, all: &[Entry], folder: &str) {
    while let Some(child) = view.list.first_child() {
        view.list.remove(&child);
    }
    let here = children_of(all, folder);
    let mut paths = Vec::new();
    for e in &here {
        let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row_box.set_margin_top(5);
        row_box.set_margin_bottom(5);
        row_box.set_margin_start(12);
        row_box.set_margin_end(12);
        let stripped = e.path.trim_end_matches('/');
        let icon = if e.is_dir {
            gtk4::Image::from_icon_name("folder-symbolic")
        } else {
            file_icon(entries::basename(stripped))
        };

        let name = gtk4::Label::new(Some(entries::basename(stripped)));
        name.set_xalign(0.0);
        name.set_hexpand(true);
        name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        view.groups.name.add_widget(&name);

        let size_text = if e.is_dir {
            tr("Folder")
        } else {
            human_size(e.size)
        };
        let size = gtk4::Label::new(Some(&size_text));
        size.set_xalign(1.0);
        view.groups.size.add_widget(&size);

        let packed_text = if e.is_dir || e.packed == 0 {
            String::new()
        } else {
            human_size(e.packed)
        };
        let packed = gtk4::Label::new(Some(&packed_text));
        packed.set_xalign(1.0);
        packed.add_css_class("dim-label");
        view.groups.packed.add_widget(&packed);

        let date = e.modified.split(' ').next().unwrap_or("").to_string();
        let modified = gtk4::Label::new(Some(&date));
        modified.add_css_class("dim-label");
        if !e.modified.is_empty() {
            modified.set_tooltip_text(Some(&e.modified));
        }
        view.groups.modified.add_widget(&modified);

        row_box.append(&icon);
        row_box.append(&name);
        row_box.append(&size);
        row_box.append(&packed);
        row_box.append(&modified);
        if e.encrypted {
            let lock = gtk4::Image::from_icon_name("channel-secure-symbolic");
            lock.set_tooltip_text(Some(&tr("Encrypted")));
            row_box.append(&lock);
        }
        let row = gtk4::ListBoxRow::new();
        row.set_child(Some(&row_box));
        view.list.append(&row);
        paths.push(e.path.clone());
    }
    *view.rows.borrow_mut() = paths;
}

/// Archive paths of the selected rows — no trailing-slash
/// stripping, 7z member arguments match the stored form.
pub fn selected_paths(view: &EntriesView) -> Vec<String> {
    let rows = view.rows.borrow();
    let mut out = Vec::new();
    let mut idx = 0u32;
    while let Some(row) = view.list.row_at_index(idx as i32) {
        if row.is_selected() {
            if let Some(p) = rows.get(idx as usize) {
                out.push(p.clone());
            }
        }
        idx += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64) -> Entry {
        Entry {
            path: path.to_string(),
            is_dir: false,
            size,
            packed: 0,
            modified: String::new(),
            encrypted: false,
            method: String::new(),
        }
    }

    #[test]
    fn implicit_directories_appear() {
        let all = vec![file("sub/zwei.txt", 10), file("eins.txt", 5)];
        let root = children_of(&all, "");
        assert!(root.iter().any(|e| e.is_dir && e.path == "sub/"));
        assert!(root.iter().any(|e| !e.is_dir && e.path == "eins.txt"));
        let sub = children_of(&all, "sub");
        assert_eq!(sub.len(), 1);
        assert_eq!(sub[0].path, "sub/zwei.txt");
    }

    #[test]
    fn deeper_nesting_stays_hidden() {
        let all = vec![file("a/b/c.txt", 1)];
        let root = children_of(&all, "");
        assert_eq!(root.len(), 1);
        assert_eq!(root[0].path, "a/");
        let a = children_of(&all, "a");
        assert_eq!(a.len(), 1);
        // Full in-archive path — the drill-down navigates by these.
        assert_eq!(a[0].path, "a/b/");
    }
}
