// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! UI module tree — windows, dialogs, views, actions.

pub mod about;
pub mod actions;
pub mod context_menu;
pub mod create_dialog;
pub mod entries_view;
pub mod extract_dialog;
pub mod open_default;
pub mod password_dialog;
pub mod sidebar;
pub mod progress_window;
pub mod state;
pub mod window;

use gtk4::prelude::*;
use std::path::PathBuf;

/// Build the application object: archive files arrive either as
/// command-line arguments or through the MIME open path — both end
/// in the same window spawn.
pub fn build_app() -> gtk4::Application {
    let app = gtk4::Application::builder()
        .application_id("org.lieraos.ragnar.Fulla")
        .flags(gtk4::gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_activate(|app| {
        window::spawn(app, None);
    });
    app.connect_open(|app, files, _hint| {
        // One window per archive — archives are documents, and two
        // open archives must never share mutable state.
        for file in files {
            if let Some(path) = file.path() {
                window::spawn(app, Some(PathBuf::from(path)));
            }
        }
    });
    app
}
