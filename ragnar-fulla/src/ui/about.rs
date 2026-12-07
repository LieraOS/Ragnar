// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! The about dialog: what this program is, who wrote it, under
//! which license it stands. Basic information every application
//! owes its users — reachable from the header bar info button.

use crate::i18n::tr;
use gtk4::prelude::*;

/// Show the about dialog above the given parent window.
pub fn show(parent: &gtk4::Window) {
    let dlg = gtk4::AboutDialog::builder()
        .transient_for(parent)
        .modal(true)
        .program_name("FULLA")
        .version(env!("CARGO_PKG_VERSION"))
        .comments(tr(
            "The archive manager of the Ragnar desktop. Create, \
             browse, verify and extract archives: zip, 7z, the tar \
             family, and everything 7-Zip can read.",
        ))
        .copyright("Copyright (C) 2026 Jörg Schröder, LieraOS Project")
        .license_type(gtk4::License::Gpl30)
        .authors(vec!["Jörg Schröder".to_string()])
        .logo_icon_name("package-x-generic")
        .build();
    // GPL-3.0-or-later is the truth of the license headers — the
    // dialog must say it, not the narrower plain GPL-3.0.
    dlg.set_license(Some(&tr(
        "This program is free software: you can redistribute it and/or \
         modify it under the terms of the GNU General Public License as \
         published by the Free Software Foundation, either version 3 of \
         the License, or (at your option) any later version.",
    )));
    dlg.present();
}
