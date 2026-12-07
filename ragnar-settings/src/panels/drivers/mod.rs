// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "Drivers" panel
// Copyright (C) 2026 LieraOS Project
//
// Truthful hardware→driver view: which kernel driver actually
// serves which device, plus the deep-configuration entry points
// that exist on the system (NVIDIA settings). Package-level driver
// selection is distribution surgery and deliberately not faked here.

mod parse;

use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{Box, Orientation};

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = common::page(&gettext("Drivers"));

    // -- Devices and their drivers ------------------------------------------
    let card = common::card();
    let devs = parse::devices();
    if devs.is_empty() {
        let r = common::row(
            &gettext("No devices found"),
            &gettext("lspci is unavailable on this system."),
            gtk4::Label::new(None).upcast(),
        );
        r.set_sensitive(false);
        card.append(&r);
    }
    for d in &devs {
        card.append(&device_row(d));
    }
    let sec = common::section(&gettext("Devices and drivers"));
    sec.append(&card);
    page.append(&sec);

    // -- Graphics driver details --------------------------------------------
    if let Some(ver) = parse::nvidia_version() {
        let sec = common::section(&gettext("Graphics driver"));
        let card = common::card();
        card.append(&info_row(
            &gettext("NVIDIA driver version"),
            &ver,
        ));
        // Deep tuning lives in the vendor tool — launched, not
        // re-implemented, because driver control panels are
        // driver-specific by nature.
        if gtk4::glib::find_program_in_path("nvidia-settings").is_some() {
            let btn = gtk4::Button::with_label(&gettext("Open NVIDIA settings"));
            btn.set_halign(gtk4::Align::Start);
            btn.connect_clicked(|_| {
                let _ = common::spawn_detached("nvidia-settings", &[]);
            });
            let bx = Box::new(Orientation::Vertical, 0);
            bx.set_margin_top(6);
            bx.append(&btn);
            card.append(&bx);
        }
        sec.append(&card);
        page.append(&sec);
    }

    page.append(&common::note(&gettext(
        "Devices without a driver are shown as unbound — a missing \
         driver is exactly what this view exists to reveal.",
    )));
    page.upcast()
}

/// One device row: description plus its binding state.
fn device_row(d: &parse::Device) -> gtk4::ListBoxRow {
    let state = match &d.driver {
        Some(drv) => format!("{} — {}", gettext("Driver"), drv),
        None => gettext("No driver bound").to_string(),
    };
    let badge = gtk4::Label::new(Some(&state));
    badge.add_css_class("dim-label");
    badge.add_css_class("caption");
    badge.set_valign(gtk4::Align::Center);
    common::row(&shorten(&d.description), &d.slot, badge.upcast())
}

/// Strip the noisy class prefix for display — "VGA compatible
/// controller: NVIDIA …" reads better without it.
fn shorten(desc: &str) -> String {
    match desc.find(':') {
        Some(i) => desc[i + 1..].trim().to_string(),
        None => desc.to_string(),
    }
}

/// Simple read-only info row.
fn info_row(label: &str, value: &str) -> gtk4::ListBoxRow {
    let v = gtk4::Label::new(Some(value));
    v.set_valign(gtk4::Align::Center);
    common::row(label, "", v.upcast())
}
