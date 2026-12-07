// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Gettext wiring: bind the ragnar-fulla textdomain once at
//! startup, then `tr()` marks every visible string.

use gettextrs::{bind_textdomain_codeset, bindtextdomain, textdomain};

/// Initialise the catalog lookup — system locale dir first, the
/// build-tree target/locale as fallback for uninstalled runs.
pub fn init() {
    let domain = "ragnar-fulla";
    // The system dir wins only when it actually carries our catalog —
    // /usr/share/locale itself always exists, so checking the bare
    // directory would make the build-tree fallback unreachable.
    let system_has_catalog = std::path::Path::new(
        "/usr/share/locale/de/LC_MESSAGES/ragnar-fulla.mo",
    )
    .exists();
    let dir = if system_has_catalog {
        "/usr/share/locale"
    } else {
        "target/locale"
    };
    let _ = bindtextdomain(domain, dir);
    let _ = bind_textdomain_codeset(domain, "UTF-8");
    let _ = textdomain(domain);
}

/// Translate `s` through the ragnar-fulla catalog.
pub fn tr(s: &str) -> String {
    gettextrs::gettext(s)
}
