// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "Desktop" panel: desktop icons and their behaviour
// Copyright (C) 2026 LieraOS Project
//
// What the desktop itself does: what right-click → delete means and
// which entries the icon context menu shows. Autostart management
// lives in the Autostart panel, panel/taskbar layout in the
// taskbar's own settings window (Taskbar tile), workspaces in the
// Workspaces panel.

use super::common;
use crate::i18n::msgid;
use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{Box, Orientation};

const VIEW_SCHEMA: &str = "org.lieraos.ragnar.view";

/// Icon context-menu entries the user may hide: (id, label).
const MENU_ENTRIES: &[(&str, &str)] = &[
    ("open-with", msgid("Open With…")),
    ("terminal", msgid("Open in Terminal")),
    ("rename", msgid("Rename…")),
];

/// "Desktop icons" section: what right-click → delete does and which
/// entries the icon menu shows. Backed by the org.lieraos.ragnar.view
/// schema of ragnar-view; None when that package is absent.
fn icon_menu_section() -> Option<Box> {
    let s = common::schema_lookup(VIEW_SCHEMA, "delete-action")?;
    let sec = common::section(&gettext("Desktop icons"));

    // Delete behaviour — two radio rows.
    let card = common::card();
    let group = gtk4::CheckButton::new();
    let current = s.string("delete-action");
    for (value, title, sub) in [
        (
            "delete",
            gettext("Delete permanently"),
            gettext("Asks for confirmation, then removes the item for good."),
        ),
        (
            "trash",
            gettext("Move to trash"),
            gettext("Keeps deleted items in the trash so they can be restored."),
        ),
    ] {
        let cb = gtk4::CheckButton::new();
        cb.set_group(Some(&group));
        cb.set_active(current == value);
        let s2 = s.clone();
        cb.connect_toggled(move |b| {
            if b.is_active() {
                let _ = s2.set_string("delete-action", value);
            }
        });
        card.append(&common::row(&title, &sub, cb.upcast()));
    }
    sec.append(&card);

    // Visibility switches for the optional menu entries.
    let menu = common::card();
    let hidden: Vec<String> = s
        .strv("context-menu-hidden")
        .iter()
        .map(|x| x.to_string())
        .collect();
    for (id, label) in MENU_ENTRIES {
        let sw = gtk4::Switch::new();
        sw.set_valign(gtk4::Align::Center);
        sw.set_active(!hidden.iter().any(|h| h == id));
        let s2 = s.clone();
        sw.connect_state_set(move |_, on| {
            let mut list: Vec<String> = s2
                .strv("context-menu-hidden")
                .iter()
                .map(|x| x.to_string())
                .collect();
            list.retain(|h| h != id);
            if !on {
                list.push((*id).to_string());
            }
            let refs: Vec<&str> = list.iter().map(String::as_str).collect();
            let _ = s2.set_strv("context-menu-hidden", refs);
            gtk4::glib::Propagation::Proceed
        });
        menu.append(&common::row(&gettext(*label), "", sw.upcast()));
    }
    let title = gtk4::Label::new(Some(&gettext("Entries in the icon menu")));
    title.set_xalign(0.0);
    title.add_css_class("dim-label");
    sec.append(&title);
    sec.append(&menu);
    Some(sec)
}

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = Box::new(Orientation::Vertical, 16);
    for m in ["top", "bottom", "start", "end"] {
        page.set_property(&format!("margin-{m}"), 24);
    }

    if let Some(sec) = icon_menu_section() {
        page.append(&sec);
    }

    page.upcast()
}
