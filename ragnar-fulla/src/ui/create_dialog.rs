// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! New-archive flow: pick the files, then one dialog for target,
//! format, compression and encryption. The format dropdown writes
//! the matching extension; capability truth comes straight from
//! the format matrix — encryption controls disable themselves for
//! formats that cannot encrypt, they never silently no-op.

use super::progress_window;
use super::window::MainWindow;
use crate::backend::create::{run_create, CreateJob};
use crate::backend::format::{capabilities, Format};
use crate::i18n::tr;
use gtk4::prelude::*;
use std::rc::Rc;

/// Writable formats in dropdown order — index-stable.
const FORMATS: [(&str, Format); 4] = [
    ("zip", Format::Zip),
    ("7z", Format::SevenZ),
    ("tar.gz", Format::TarGz),
    ("tar.xz", Format::TarXz),
];

/// Start the create flow with a files-first picker.
pub fn spawn(main: &Rc<MainWindow>) {
    let dlg = gtk4::FileDialog::builder()
        .title(tr("Choose files to pack"))
        .build();
    let main2 = main.clone();
    dlg.open_multiple(
        Some(&main.window),
        gtk4::gio::Cancellable::NONE,
        move |res| {
            let Ok(files) = res else { return };
            let mut paths = Vec::new();
            let mut i = 0;
            while let Some(obj) = files.item(i) {
                if let Ok(f) = obj.downcast::<gtk4::gio::File>() {
                    if let Some(p) = f.path() {
                        paths.push(p);
                    }
                }
                i += 1;
            }
            if paths.is_empty() {
                return;
            }
            ask_options(&main2, paths);
        },
    );
}

/// Start the create flow with files already chosen — dropped onto
/// the empty window, for instance. The picker is skipped; the
/// options dialog is the same one.
pub fn spawn_with_files(main: &Rc<MainWindow>, paths: Vec<std::path::PathBuf>) {
    if paths.is_empty() {
        return;
    }
    ask_options(main, paths);
}

/// The options dialog — target name, format, level, encryption.
fn ask_options(main: &Rc<MainWindow>, sources: Vec<std::path::PathBuf>) {
    let dlg = gtk4::Window::builder()
        .title(tr("Create archive"))
        .transient_for(&main.window)
        .modal(true)
        .default_width(480)
        .build();
    let grid = gtk4::Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(10);
    grid.set_margin_top(18);
    grid.set_margin_bottom(18);
    grid.set_margin_start(18);
    grid.set_margin_end(18);

    grid.attach(&gtk4::Label::new(Some(&tr("Archive name:"))), 0, 0, 1, 1);
    let name = gtk4::Entry::new();
    // Suggest the first source's stem as the archive name — the
    // user dropping "bericht.pdf" expects "bericht.zip", not a
    // generic placeholder. Falls back to "archive" for odd names.
    let stem = sources
        .first()
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "archive".into());
    name.set_text(&format!("{stem}.zip"));
    name.set_hexpand(true);
    grid.attach(&name, 1, 0, 1, 1);

    grid.attach(&gtk4::Label::new(Some(&tr("Format:"))), 0, 1, 1, 1);
    let format_names: Vec<&str> = FORMATS.iter().map(|(n, _)| *n).collect();
    let format = gtk4::DropDown::from_strings(&format_names);
    grid.attach(&format, 1, 1, 1, 1);

    grid.attach(&gtk4::Label::new(Some(&tr("Compression:"))), 0, 2, 1, 1);
    let level = gtk4::DropDown::from_strings(&[
        &tr("Store (no compression)"),
        &tr("Fast"),
        &tr("Normal"),
        &tr("Maximum"),
    ]);
    level.set_selected(2);
    grid.attach(&level, 1, 2, 1, 1);

    grid.attach(&gtk4::Label::new(Some(&tr("Password (optional):"))), 0, 3, 1, 1);
    let pw = gtk4::PasswordEntry::new();
    pw.set_show_peek_icon(true);
    grid.attach(&pw, 1, 3, 1, 1);

    let encrypt_names = gtk4::CheckButton::with_label(&tr("Also encrypt file names"));
    encrypt_names.set_sensitive(false);
    grid.attach(&encrypt_names, 1, 4, 1, 1);

    // Capability truth: switching formats rewrites the extension and
    // enables only what the format can actually do.
    {
        let name2 = name.clone();
        let enc = encrypt_names.clone();
        format.connect_selected_notify(move |dd| {
            let (ext, fmt) = FORMATS[dd.selected() as usize];
            let caps = capabilities(fmt);
            enc.set_sensitive(caps.encrypt_headers);
            if !caps.encrypt_headers {
                enc.set_active(false);
            }
            // Replace the extension honestly — strip everything after
            // the first dot of the final component.
            let base = name2.text().to_string();
            let stem = base.split('.').next().unwrap_or("archive");
            name2.set_text(&format!("{stem}.{ext}"));
        });
    }

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.set_halign(gtk4::Align::End);
    let cancel = gtk4::Button::with_label(&tr("Cancel"));
    let ok = gtk4::Button::with_label(&tr("Create"));
    ok.add_css_class("suggested-action");
    row.append(&cancel);
    row.append(&ok);
    grid.attach(&row, 0, 5, 2, 1);
    dlg.set_child(Some(&grid));

    let dlg2 = dlg.clone();
    cancel.connect_clicked(move |_| dlg2.close());

    let main2 = main.clone();
    let dlg_parent = dlg.clone();
    let dlg3 = dlg.clone();
    ok.connect_clicked(move |_| {
        let fname = name.text().to_string();
        if fname.trim().is_empty() {
            return;
        }
        let (_, fmt) = FORMATS[format.selected() as usize];
        let levels = [0u8, 3, 5, 9];
        let lvl = levels[level.selected() as usize];
        let password = {
            let t = pw.text().to_string();
            if t.is_empty() { None } else { Some(t) }
        };
        let mhe = encrypt_names.is_active();
        let sources2 = sources.clone();
        let main3 = main2.clone();
        let save = gtk4::FileDialog::builder()
            .title(tr("Save archive as"))
            .initial_name(&fname)
            .build();
        let dlg_close = dlg3.clone();
        save.save(Some(&dlg_parent), gtk4::gio::Cancellable::NONE, move |res| {
            let Ok(file) = res else { return };
            let Some(target) = file.path() else { return };
            dlg_close.close();
            let job = CreateJob {
                archive: target,
                sources: sources2,
                format: fmt,
                level: lvl,
                password,
                encrypt_headers: mhe,
            };
            progress_window::launch(
                &main3.window,
                &tr("Creating archive"),
                move |tx, cancel| {
                    run_create(job, tx, cancel);
                },
                {
                    let main4 = main3.clone();
                    move |res| match res {
                        Ok(()) => main4.status.set_label(&tr("Archive created")),
                        Err(e) if e == "cancelled" => {
                            main4.status.set_label(&tr("Creation cancelled"))
                        }
                        Err(e) => main4
                            .status
                            .set_label(&format!("{}: {e}", tr("Creation failed"))),
                    }
                },
            );
        });
    });
    dlg.present();
}
