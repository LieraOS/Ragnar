// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Fulla — the casket-bearer. The Ragnar archive manager.

use gtk4::prelude::*;

mod backend;
mod i18n;
mod ui;

fn main() {
    i18n::init();
    let app = ui::build_app();
    app.run();
}
