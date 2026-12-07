// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Password prompt for encrypted archives. Hands the entered
//! password (or None on cancel) to the caller's closure — the
//! caller decides what to retry with it.

use crate::i18n::tr;
use gtk4::prelude::*;

/// Ask for a password, then run `on_answer` with Some(password)
/// or None when the user cancelled.
pub fn ask<F: Fn(Option<String>) + 'static>(parent: &gtk4::Window, on_answer: F) {
    let dlg = gtk4::Window::builder()
        .title(tr("Password required"))
        .transient_for(parent)
        .modal(true)
        .default_width(360)
        .build();
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    vbox.set_margin_top(18);
    vbox.set_margin_bottom(18);
    vbox.set_margin_start(18);
    vbox.set_margin_end(18);
    vbox.append(&gtk4::Label::new(Some(&tr(
        "This archive is encrypted. Enter its password:",
    ))));
    let entry = gtk4::PasswordEntry::new();
    entry.set_show_peek_icon(true);
    vbox.append(&entry);
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.set_halign(gtk4::Align::End);
    let cancel = gtk4::Button::with_label(&tr("Cancel"));
    let ok = gtk4::Button::with_label(&tr("OK"));
    ok.add_css_class("suggested-action");
    row.append(&cancel);
    row.append(&ok);
    vbox.append(&row);
    dlg.set_child(Some(&vbox));

    let on_answer = std::rc::Rc::new(on_answer);
    let dlg2 = dlg.clone();
    let oa = on_answer.clone();
    cancel.connect_clicked(move |_| {
        oa(None);
        dlg2.close();
    });
    let dlg3 = dlg.clone();
    let oa2 = on_answer.clone();
    let fire = move |entry: &gtk4::PasswordEntry, dlg: &gtk4::Window| {
        let text = entry.text().to_string();
        oa2(if text.is_empty() { None } else { Some(text) });
        dlg.close();
    };
    let entry2 = entry.clone();
    let dlg4 = dlg.clone();
    let fire2 = fire.clone();
    ok.connect_clicked(move |_| fire2(&entry2, &dlg4));
    entry.connect_activate(move |e| fire(e, &dlg3));
    dlg.present();
}
