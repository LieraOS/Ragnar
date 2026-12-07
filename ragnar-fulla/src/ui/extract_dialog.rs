// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Extract flow: choose destination and conflict behaviour in one
//! dialog, then the worker runs behind the progress window.
//! Selected entries extract; empty selection means the whole
//! archive — one action, both truths, honestly labelled.

use super::entries_view::selected_paths;
use super::progress_window;
use super::window::MainWindow;
use crate::backend::extract::{run_extract, Overwrite};
use crate::i18n::tr;
use gtk4::prelude::*;
use std::rc::Rc;

/// Start the extract flow for the current selection or everything.
pub fn spawn(main: &Rc<MainWindow>) {
    let Some(archive) = main.state.archive.borrow().clone() else {
        return;
    };
    let password = main.state.password.borrow().clone();
    let selection = selected_paths(&main.view);
    let whole = selection.is_empty();

    // -- The one dialog: destination plus conflict choice ---------------
    let dlg = gtk4::Window::builder()
        .title(if whole {
            tr("Extract archive")
        } else {
            tr("Extract selected entries")
        })
        .transient_for(&main.window)
        .modal(true)
        .default_width(460)
        .build();
    let grid = gtk4::Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(10);
    grid.set_margin_top(18);
    grid.set_margin_bottom(18);
    grid.set_margin_start(18);
    grid.set_margin_end(18);

    grid.attach(&gtk4::Label::new(Some(&tr("Destination:"))), 0, 0, 1, 1);
    let dest_label = gtk4::Label::new(Some(&tr("(no folder chosen)")));
    dest_label.set_xalign(0.0);
    dest_label.set_hexpand(true);
    dest_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    let pick = gtk4::Button::with_label(&tr("Choose…"));
    let dest_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    dest_row.append(&dest_label);
    dest_row.append(&pick);
    grid.attach(&dest_row, 1, 0, 1, 1);

    grid.attach(
        &gtk4::Label::new(Some(&tr("When files exist:"))),
        0, 1, 1, 1,
    );
    let conflict = gtk4::DropDown::from_strings(&[
        &tr("Ask-less overwrite"),
        &tr("Skip existing files"),
        &tr("Keep both (auto-rename)"),
    ]);
    conflict.set_selected(2);
    grid.attach(&conflict, 1, 1, 1, 1);

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.set_halign(gtk4::Align::End);
    let cancel = gtk4::Button::with_label(&tr("Cancel"));
    let ok = gtk4::Button::with_label(&tr("Extract"));
    ok.add_css_class("suggested-action");
    ok.set_sensitive(false);
    row.append(&cancel);
    row.append(&ok);
    grid.attach(&row, 0, 2, 2, 1);
    dlg.set_child(Some(&grid));

    // Destination picking — the chosen path lives in a shared cell.
    let dest: Rc<std::cell::RefCell<Option<std::path::PathBuf>>> =
        Rc::new(std::cell::RefCell::new(None));
    {
        let dest = dest.clone();
        let ok2 = ok.clone();
        let dlg2 = dlg.clone();
        pick.connect_clicked(move |_| {
            let fd = gtk4::FileDialog::builder()
                .title(tr("Choose extraction folder"))
                .build();
            let dest = dest.clone();
            let dest_label = dest_label.clone();
            let ok3 = ok2.clone();
            fd.select_folder(Some(&dlg2), gtk4::gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(p) = file.path() {
                        dest_label.set_label(&p.display().to_string());
                        *dest.borrow_mut() = Some(p);
                        ok3.set_sensitive(true);
                    }
                }
            });
        });
    }

    let dlg3 = dlg.clone();
    cancel.connect_clicked(move |_| dlg3.close());

    let main2 = main.clone();
    let dlg4 = dlg.clone();
    ok.connect_clicked(move |_| {
        let Some(target) = dest.borrow().clone() else {
            return;
        };
        let overwrite = match conflict.selected() {
            0 => Overwrite::Overwrite,
            1 => Overwrite::Skip,
            _ => Overwrite::Rename,
        };
        dlg4.close();
        let archive2 = archive.clone();
        let members = selection.clone();
        let pw = password.clone();
        let main3 = main2.clone();
        progress_window::launch(
            &main2.window,
            &tr("Extracting"),
            move |tx, cancel| {
                run_extract(archive2, target, members, pw, overwrite, tx, cancel);
            },
            move |res| match res {
                Ok(()) => main3.status.set_label(&tr("Extraction complete")),
                Err(e) if e == "cancelled" => {
                    main3.status.set_label(&tr("Extraction cancelled"))
                }
                Err(e) => main3
                    .status
                    .set_label(&format!("{}: {e}", tr("Extraction failed"))),
            },
        );
    });
    dlg.present();
}
