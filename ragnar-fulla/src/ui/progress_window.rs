// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Progress window plus the worker bridge. Backend run_* functions
//! want a Sender and a cancel flag; the window wants a Receiver and
//! a cancel button. `launch` ties both ends together in one call so
//! no action ever wires the pieces inconsistently.

use crate::backend::extract::Progress;
use crate::i18n::tr;
use gtk4::glib;
use gtk4::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Start a worker behind a fresh progress window.
/// `worker` receives the channel sender and the cancel flag — it is
/// expected to hand them to one of the backend run_* functions.
/// `on_done` runs once on the main loop with the terminal result.
pub fn launch<W, D>(parent: &gtk4::Window, title: &str, worker: W, on_done: D)
where
    W: FnOnce(Sender<Progress>, Arc<AtomicBool>),
    D: Fn(Result<(), String>) + 'static,
{
    let (tx, rx) = channel::<Progress>();
    let cancel = Arc::new(AtomicBool::new(false));
    worker(tx, cancel.clone());
    spawn_window(parent, title, rx, cancel, on_done);
}

/// The visible half: a modal window with bar, current file and a
/// cancel button wired straight to the worker's flag.
fn spawn_window<D: Fn(Result<(), String>) + 'static>(
    parent: &gtk4::Window,
    title: &str,
    rx: Receiver<Progress>,
    cancel: Arc<AtomicBool>,
    on_done: D,
) {
    let window = gtk4::Window::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .default_width(420)
        .build();
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    vbox.set_margin_top(18);
    vbox.set_margin_bottom(18);
    vbox.set_margin_start(18);
    vbox.set_margin_end(18);
    let bar = gtk4::ProgressBar::new();
    bar.set_show_text(true);
    let file_label = gtk4::Label::new(None);
    file_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    file_label.set_xalign(0.0);
    let cancel_btn = gtk4::Button::with_label(&tr("Cancel"));
    cancel_btn.connect_clicked(move |_| {
        cancel.store(true, Ordering::Relaxed);
    });
    vbox.append(&bar);
    vbox.append(&file_label);
    vbox.append(&cancel_btn);
    window.set_child(Some(&vbox));
    window.present();

    // Bridge threads: the blocking recv lives on a pump thread, the
    // main loop polls a second channel non-blockingly. GTK objects
    // are only ever touched here, on the main loop.
    let (rtx, rrx) = channel::<Progress>();
    std::thread::spawn(move || {
        while let Ok(p) = rx.recv() {
            if rtx.send(p).is_err() {
                break;
            }
        }
    });
    let rrx = std::cell::RefCell::new(rrx);
    let on_done = std::cell::RefCell::new(Some(on_done));
    let win_weak = window.downgrade();
    glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
        // Drain every pending message — one per tick would lag
        // behind fast workers on small archives.
        let mut terminal: Option<Result<(), String>> = None;
        loop {
            match rrx.borrow_mut().try_recv() {
                Ok(Progress::Update(pct, file)) => {
                    bar.set_fraction(f64::from(pct) / 100.0);
                    bar.set_text(Some(&format!("{pct}%")));
                    if let Some(f) = file {
                        file_label.set_label(&f);
                    }
                }
                Ok(Progress::Finished(res)) => {
                    terminal = Some(res);
                    break;
                }
                Err(_) => break,
            }
        }
        if let Some(res) = terminal {
            if let Some(cb) = on_done.borrow_mut().take() {
                cb(res);
            }
            if let Some(w) = win_weak.upgrade() {
                w.close();
            }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}
