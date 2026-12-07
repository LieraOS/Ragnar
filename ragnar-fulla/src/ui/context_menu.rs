// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! The right-click menu for archive entries: Open with the system
//! application, streaming preview, extract, delete. A plain popover
//! with real buttons — no GAction indirection, every click wires
//! straight to the action it means.

use super::window::MainWindow;
use crate::i18n::tr;
use gtk4::prelude::*;
use std::rc::Rc;

/// Show the context menu for `member` at the pointer position.
pub fn pop(main: &Rc<MainWindow>, member: &str, x: f64, y: f64) {
    let popover = gtk4::Popover::new();
    popover.set_has_arrow(false);
    popover.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(
        x as i32, y as i32, 1, 1,
    )));
    let menu = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    menu.set_margin_top(6);
    menu.set_margin_bottom(6);
    menu.set_margin_start(6);
    menu.set_margin_end(6);

    let is_dir = member.ends_with('/');
    if !is_dir {
        add_item(&menu, &tr("Open"), {
            let main = main.clone();
            let member = member.to_string();
            let popover = popover.clone();
            move || {
                popover.popdown();
                let Some(archive) = main.state.archive.borrow().clone() else {
                    return;
                };
                let pw = main.state.password.borrow().clone();
                let status = main.status.clone();
                let status2 = main.status.clone();
                super::open_default::open_with_default(
                    archive,
                    member.clone(),
                    pw,
                    move |e| {
                        status.set_label(&format!("{}: {e}", tr("Cannot open archive")));
                    },
                    move |s| {
                        status2.set_label(&s);
                    },
                );
            }
        });
    }
    add_item(&menu, &tr("Extract"), {
        let main = main.clone();
        let popover = popover.clone();
        move || {
            popover.popdown();
            super::extract_dialog::spawn(&main);
        }
    });
    if !is_dir {
        add_item(&menu, &tr("Delete"), {
            let main = main.clone();
            let popover = popover.clone();
            move || {
                popover.popdown();
                super::actions::delete_selected(&main);
            }
        });
    }

    popover.set_child(Some(&menu));
    // Parenting to the list widget keeps positioning in list
    // coordinates — where the click actually happened.
    popover.set_parent(&main.view.list);
    popover.popup();
}

/// One menu row as a flat full-width button.
fn add_item(menu: &gtk4::Box, label: &str, on_click: impl Fn() + 'static) {
    let btn = gtk4::Button::with_label(label);
    btn.add_css_class("flat");
    btn.set_hexpand(true);
    btn.child().and_downcast::<gtk4::Label>().map(|l| l.set_xalign(0.0));
    btn.connect_clicked(move |_| on_click());
    menu.append(&btn);
}
