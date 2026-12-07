// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "Workspaces" panel
// Copyright (C) 2026 LieraOS Project
//
// Virtual desktops as a first-class topic: how many exist, what
// they are called, how long the switch hint stays on screen.
// Written into the compositor's rc.xml (<desktops>) and reloaded
// live — the file is the interface. labwc supports all of this
// today, so nothing here is advanced or compositor-locked.

use crate::panels::{common, rcxml};
use gettextrs::gettext;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Write a `<desktops>` child element value and reload the
/// compositor so it applies immediately.
fn set_desktops(key: &str, val: &str) {
    rcxml::set_section("desktops", key, val);
    rcxml::reload();
}

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = common::page(&gettext("Workspaces"));

    // -- Count + popup time -------------------------------------------
    // The count spin is built manually (not via a shared helper) so
    // a change re-renders the names card below.
    let card = common::card();
    let names_card = common::card();
    let entries: Rc<RefCell<Vec<gtk4::Entry>>> = Rc::new(RefCell::new(Vec::new()));
    let render_names = {
        let card = names_card.clone();
        let entries = entries.clone();
        Rc::new(move || {
            while let Some(c) = card.first_child() {
                card.remove(&c);
            }
            let n = rcxml::get_attr("desktops", "number")
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(4)
                .clamp(1, 12);
            let cur = rcxml::get_names();
            let mut store = entries.borrow_mut();
            store.clear();
            for i in 0..n {
                let e = gtk4::Entry::builder()
                    .text(cur.get(i).map(String::as_str).unwrap_or(""))
                    .placeholder_text(format!("{} {}", gettext("Workspace"), i + 1))
                    .valign(gtk4::Align::Center)
                    .build();
                {
                    // Commit on Enter or focus-leave — collect every
                    // entry, positional order is what the compositor
                    // reads.
                    let all = entries.clone();
                    let save = move || {
                        let names: Vec<String> =
                            all.borrow().iter().map(|e| e.text().to_string()).collect();
                        rcxml::set_names(&names);
                    };
                    let s = save.clone();
                    e.connect_activate(move |_| s());
                    let focus = gtk4::EventControllerFocus::new();
                    focus.connect_leave(move |_| save());
                    e.add_controller(focus);
                }
                card.append(&common::row(
                    &format!("{} {}", gettext("Workspace"), i + 1),
                    "",
                    e.clone().upcast(),
                ));
                store.push(e);
            }
        })
    };
    render_names();
    {
        let cur = rcxml::get_attr("desktops", "number")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(4.0);
        let spin = common::spin(1.0, 12.0, 1.0);
        spin.set_value(cur);
        spin.set_valign(gtk4::Align::Center);
        let render = render_names.clone();
        spin.connect_value_changed(move |s| {
            rcxml::set_attr("desktops", "number", &(s.value() as i64).to_string());
            rcxml::reload();
            render();
        });
        card.append(&common::row(
            &gettext("Number of workspaces"),
            &gettext("How many virtual desktops exist."),
            spin.upcast(),
        ));
    }
    {
        // popupTime is a child element of <desktops> (number is the
        // attribute — the docs' <desktops><popupTime> notation).
        let cur = rcxml::get_section("desktops", "popupTime")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(1000.0);
        let spin = common::spin(0.0, 5000.0, 100.0);
        spin.set_value(cur);
        spin.set_valign(gtk4::Align::Center);
        spin.connect_value_changed(move |s| {
            set_desktops("popupTime", &(s.value() as i64).to_string());
        });
        card.append(&common::row(
            &gettext("Workspace popup time"),
            &gettext("Milliseconds the workspace switch hint stays on screen."),
            spin.upcast(),
        ));
    }

    // Cards directly on the page — the page title already names
    // the topic, a second section heading would repeat it.
    page.append(&card);
    page.append(&names_card);
    page.append(&common::note(&gettext(
        "Names show in the workspace switcher. Empty fields keep \
         their generated name.",
    )));

    page.upcast()
}
