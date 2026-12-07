// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! The archive-probing and mutating actions wired to the toolbar:
//! integrity test, add files, delete entries. Each runs its worker
//! behind the progress window; mutations reload the archive after
//! success because the displayed content must be re-read truth,
//! never optimistic assumption.

use super::entries_view::selected_paths;
use super::progress_window;
use super::window::{open_archive, MainWindow};
use crate::backend::test_archive::run_test;
use crate::backend::update::{run_add, run_delete};
use crate::i18n::tr;
use gtk4::prelude::*;
use std::rc::Rc;

/// Integrity test of the whole archive.
pub fn test_archive(main: &Rc<MainWindow>) {
    let Some(archive) = main.state.archive.borrow().clone() else {
        return;
    };
    let password = main.state.password.borrow().clone();
    let main2 = main.clone();
    progress_window::launch(
        &main.window,
        &tr("Testing archive"),
        move |tx, cancel| {
            run_test(archive, password, tx, cancel);
        },
        move |res| {
            // A test exists to answer a question — the answer must
            // be unmissable. The status bar alone swallows it.
            match res {
                Ok(()) => {
                    main2.status
                        .set_label(&tr("Integrity test passed — no errors found"));
                    result_dialog(
                        &main2.window,
                        &tr("Integrity test passed"),
                        &tr("No errors were found in this archive."),
                    );
                }
                Err(e) if e == "cancelled" => {
                    main2.status.set_label(&tr("Test cancelled"))
                }
                Err(e) => {
                    main2.status
                        .set_label(&format!("{}: {e}", tr("Integrity test failed")));
                    result_dialog(
                        &main2.window,
                        &tr("Integrity test failed"),
                        &tr("The archive is damaged or unreadable — see the status line for details."),
                    );
                }
            }
        },
    );
}

/// Add files chosen in a picker into the open archive.
pub fn add_files(main: &Rc<MainWindow>) {
    let Some(archive) = main.state.archive.borrow().clone() else {
        return;
    };
    let password = main.state.password.borrow().clone();
    let dlg = gtk4::FileDialog::builder()
        .title(tr("Choose files to add"))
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
            let archive2 = archive.clone();
            let archive3 = archive.clone();
            let pw = password.clone();
            let main3 = main2.clone();
            let main4 = main2.clone();
            progress_window::launch(
                &main2.window,
                &tr("Adding files"),
                move |tx, cancel| {
                    run_add(archive2, paths, pw, tx, cancel);
                },
                move |res| match res {
                    Ok(()) => {
                        // Re-read the archive — displayed truth.
                        open_archive(main3.clone(), archive3.clone());
                    }
                    Err(e) => main3
                        .status
                        .set_label(&format!("{}: {e}", tr("Adding failed"))),
                },
            );
            let _ = main4;
        },
    );
}

/// Delete the selected entries after explicit confirmation —
/// archive deletion is irreversible, so the user must say so.
pub fn delete_selected(main: &Rc<MainWindow>) {
    let Some(archive) = main.state.archive.borrow().clone() else {
        return;
    };
    let members = selected_paths(&main.view);
    if members.is_empty() {
        main.status
            .set_label(&tr("Nothing selected — select entries to delete"));
        return;
    }
    let password = main.state.password.borrow().clone();
    let confirm = gtk4::AlertDialog::builder()
        .message(tr("Delete the selected entries from the archive?"))
        .detail(tr("This cannot be undone."))
        .modal(true)
        .build();
    let labels = [tr("Cancel"), tr("Delete")];
    confirm.set_buttons(&[&labels[0], &labels[1]]);
    confirm.set_cancel_button(0);
    confirm.set_default_button(1);
    let main2 = main.clone();
    confirm.choose(Some(&main.window), gtk4::gio::Cancellable::NONE, move |resp| {
        if resp != Ok(1) {
            return;
        }
        let archive2 = archive.clone();
        let archive3 = archive.clone();
        let pw = password.clone();
        let main3 = main2.clone();
        let members2 = members.clone();
        progress_window::launch(
            &main2.window,
            &tr("Deleting entries"),
            move |tx, cancel| {
                run_delete(archive2, members2, pw, tx, cancel);
            },
            move |res| match res {
                Ok(()) => {
                    open_archive(main3.clone(), archive3.clone());
                }
                Err(e) => main3
                    .status
                    .set_label(&format!("{}: {e}", tr("Deletion failed"))),
            },
        );
    });

}

/// A simple modal result dialog — one message, one OK button.
fn result_dialog(parent: &gtk4::Window, heading: &str, body: &str) {
    let dlg = gtk4::AlertDialog::builder()
        .message(heading)
        .detail(body)
        .modal(true)
        .build();
    let ok = tr("OK");
    dlg.set_buttons(&[&ok]);
    dlg.choose(Some(parent), gtk4::gio::Cancellable::NONE, |_| {});
}
