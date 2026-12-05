// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-eye — the dialogs: unsaved-changes prompt, properties.
//
// The save/discard/cancel prompt lived twice in window.rs almost
// verbatim (image switch and window close) — it exists exactly
// once now and both callers share it.

use crate::{decode, state::State};
use gtk4::prelude::*;
use std::rc::Rc;

/// Button indices of the unsaved-changes prompt.
pub const SAVE: i32 = 0;
pub const DISCARD: i32 = 1;

/// Ask "Änderungen speichern?" — the single honest implementation.
/// The callback receives SAVE or DISCARD; anything else is cancel.
pub fn ask_unsaved(win: &gtk4::ApplicationWindow, detail: &str, cb: impl FnOnce(i32) + 'static) {
    let dlg = gtk4::AlertDialog::builder()
        .message(crate::i18n::tr("Änderungen speichern?"))
        .detail(detail)
        .buttons(vec![
            crate::i18n::tr("Speichern"),
            crate::i18n::tr("Verwerfen"),
            crate::i18n::tr("Abbrechen"),
        ])
        .build();
    dlg.choose(Some(win), gtk4::gio::Cancellable::NONE, move |r| {
        if let Ok(choice) = r {
            cb(choice);
        }
    });
}

/// Properties dialog: a real window with labelled rows, like the
/// file manager's properties — name, full path, format, pixel
/// dimensions, file size, modified time.
pub fn show_properties(win: &gtk4::ApplicationWindow, state: &Rc<State>) {
    let p = state.current.borrow().clone();
    let (w, h) = state
        .decoded
        .borrow()
        .as_ref()
        .map(|d| (d.width, d.height))
        .unwrap_or((0, 0));
    let meta = std::fs::metadata(&p).ok();
    let size = meta
        .as_ref()
        .map(|m| {
            let mib = m.len() as f64 / 1_048_576.0;
            if mib >= 1.0 {
                format!("{:.1} MiB ({} Bytes)", mib, m.len())
            } else {
                format!("{} Bytes", m.len())
            }
        })
        .unwrap_or_else(|| "?".into());
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .map(|t| {
            let secs = t
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            gtk4::glib::DateTime::from_unix_local(secs as i64)
                .map(|d| d.format("%x %X").unwrap().to_string())
                .unwrap_or_else(|_| "?".into())
        })
        .unwrap_or_else(|| "?".into());
    let rows = [
        (
            crate::i18n::tr("Name"),
            p.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string(),
        ),
        (
            crate::i18n::tr("Ort"),
            p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default(),
        ),
        (
            crate::i18n::tr("Format"),
            decode::ext_of(&p.to_string_lossy()).to_uppercase(),
        ),
        (crate::i18n::tr("Maße"), format!("{w} × {h}")),
        (crate::i18n::tr("Größe"), size),
        (crate::i18n::tr("Geändert"), mtime),
    ];
    let grid = gtk4::Grid::builder()
        .row_spacing(8)
        .column_spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    for (i, (k, v)) in rows.iter().enumerate() {
        let key = gtk4::Label::new(Some(k));
        key.set_xalign(0.0);
        key.add_css_class("dim-label");
        let val = gtk4::Label::new(Some(v));
        val.set_xalign(0.0);
        val.set_selectable(true);
        val.set_wrap(true);
        grid.attach(&key, 0, i as i32, 1, 1);
        grid.attach(&val, 1, i as i32, 1, 1);
    }
    let dlg = gtk4::Window::builder()
        .transient_for(win)
        .modal(true)
        .title(crate::i18n::tr("Eigenschaften"))
        .default_width(420)
        .build();
    dlg.set_child(Some(&grid));
    dlg.present();
}
