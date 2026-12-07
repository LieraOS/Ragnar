// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "System services" panel (advanced mode)
// Copyright (C) 2026 LieraOS Project
//
// Live systemd service management: system and user units with
// running/autostart control. System-unit writes pass through
// pkexec interactively. System-critical units render locked.
// Advanced-only by tile registration — the audience knows what
// a unit is.

mod ctl;
mod model;
mod row;

use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{ListBox, ScrolledWindow};

/// Refill `list` with the units of one manager. Plain function so
/// row callbacks can trigger a full truthful repaint after a write
/// without any closure self-reference.
fn repopulate(list: &ListBox, user_scope: bool) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    for u in model::units(user_scope) {
        let on_change = {
            let list = list.clone();
            move || repopulate(&list, user_scope)
        };
        let r = row::unit_row(&u, on_change);
        // The unit name travels in the widget name so the search
        // filter matches without walking the row's children.
        r.set_widget_name(&u.name);
        list.append(&r);
    }
}

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = common::page(&gettext("System services"));

    // -- Scope selector ------------------------------------------------------
    let scope = gtk4::DropDown::from_strings(&[
        &gettext("System services"),
        &gettext("User services"),
    ]);
    scope.set_valign(gtk4::Align::Center);
    let card = common::card();
    card.append(&common::row(
        &gettext("Scope"),
        &gettext("System units ask for administrator confirmation on change."),
        scope.clone().upcast(),
    ));
    page.append(&card);

    // -- Filter ---------------------------------------------------------------
    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some(&gettext("Filter services…")));
    page.append(&search);

    let list = ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::None);
    list.add_css_class("boxed-list");
    let scroll = ScrolledWindow::builder()
        .child(&list)
        .min_content_height(420)
        .vexpand(true)
        .build();
    page.append(&scroll);

    {
        let search = search.clone();
        list.set_filter_func(move |row| {
            let n = search.text().to_lowercase();
            n.is_empty() || row.widget_name().to_lowercase().contains(&n)
        });
    }
    {
        let list = list.clone();
        search.connect_search_changed(move |_| list.invalidate_filter());
    }

    // Scope switching = full repaint of the other manager's units.
    {
        let list = list.clone();
        scope.connect_selected_notify(move |d| {
            repopulate(&list, d.selected() == 1);
        });
    }

    repopulate(&list, false);
    page.upcast()
}
