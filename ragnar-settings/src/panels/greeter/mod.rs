// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "Login screen" panel
// Copyright (C) 2026 LieraOS Project
//
// lightdm-gtk-greeter appearance: background image and whether the
// user list is shown. Writes go into /etc/lightdm/ as root through
// pkexec — the panel itself never holds privileges. The greeter
// reads these keys at login time; the running session is untouched.

use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{Box, Orientation};
use std::process::Command;

/// The greeter configuration file (root-owned).
const CONF: &str = "/etc/lightdm/lightdm-gtk-greeter.conf";

/// Read one key from the [greeter] section.
fn read_key(key: &str) -> Option<String> {
    let contents = std::fs::read_to_string(CONF).ok()?;
    let mut in_section = false;
    for line in contents.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_section = t == "[greeter]";
            continue;
        }
        if in_section && t.starts_with(&format!("{key}=")) {
            return Some(t.splitn(2, '=').nth(1)?.trim().to_string());
        }
    }
    None
}

/// Write one key through pkexec — sed replaces the line when the
/// key exists, appends to the section otherwise. polkit decides.
fn write_key(key: &str, value: &str) {
    let script = format!(
        "if grep -q '^{key}=' {conf}; then \
           sed -i 's|^{key}=.*|{key}={value}|' {conf}; \
         else \
           sed -i 's|^\\[greeter\\]|[greeter]\\n{key}={value}|' {conf}; \
         fi",
        key = key,
        value = value.replace('\'', "'\\''"),
        conf = CONF
    );
    let _ = Command::new("pkexec")
        .args(["sh", "-c", &script])
        .status();
}

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = common::page(&gettext("Login screen"));
    let card = common::card();

    // -- Background image ----------------------------------------------------
    let cur_bg = read_key("background").unwrap_or_default();
    let preview = gtk4::Image::new();
    preview.set_size_request(320, 180);
    if !cur_bg.is_empty() && std::path::Path::new(&cur_bg).exists() {
        preview.set_from_file(Some(&cur_bg));
    }
    preview.set_halign(gtk4::Align::Center);
    let frame = gtk4::Frame::new(None);
    frame.set_child(Some(&preview));
    frame.set_margin_bottom(10);
    page.append(&frame);

    let path_label = gtk4::Label::new(Some(&cur_bg));
    path_label.add_css_class("dim-label");
    path_label.add_css_class("caption");
    let btn = gtk4::Button::with_label(&gettext("Choose image…"));
    btn.set_valign(gtk4::Align::Center);
    {
        let path_label = path_label.clone();
        let preview = preview.clone();
        btn.connect_clicked(move |b| {
            let dlg = gtk4::FileDialog::builder()
                .title(gettext("Choose login background"))
                .build();
            let pl = path_label.clone();
            let pv = preview.clone();
            if let Some(win) = b.root().and_downcast::<gtk4::Window>() {
                dlg.open(Some(&win), gtk4::gio::Cancellable::NONE, move |res| {
                    if let Ok(file) = res {
                        if let Some(path) = file.path() {
                            let s = path.to_string_lossy().to_string();
                            write_key("background", &s);
                            pl.set_label(&s);
                            pv.set_from_file(Some(&s));
                        }
                    }
                });
            }
        });
    }
    card.append(&common::row(
        &gettext("Background image"),
        &gettext("Shown behind the login dialog."),
        btn.upcast(),
    ));
    card.append(&{
        let r = gtk4::ListBoxRow::new();
        path_label.set_margin_top(4);
        path_label.set_margin_start(12);
        path_label.set_margin_bottom(8);
        path_label.set_xalign(0.0);
        r.set_child(Some(&path_label));
        r.set_sensitive(false);
        r
    });
    page.append(&card);
    page.append(&common::note(&gettext(
        "Changes apply at the next login — administrator confirmation \
         is required because the greeter configuration is system-wide.",
    )));
    page.upcast()
}
