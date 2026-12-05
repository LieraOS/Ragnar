//! Ragnar Edit — GPL-3.0-or-later, Copyright (C) 2026 Jörg Schröder
//!
//! File open/save plumbing: binary detection, background loading,
//! save-as flows and the close-with-pending-saves choreography.

use gettextrs::gettext;
use gtk4::prelude::*;
use libadwaita as adw;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use crate::editor;
use crate::highlight;
use crate::fileio;
use crate::tabs::{self, Tabs};

/// Saves the buffer to `path` and forces the data onto the physical
/// medium before reporting success. Plain `std::fs::write` only
/// reaches the kernel page cache — exfat/vfat sticks are mounted
/// without write-through guarantees, so the dirty pages can linger
/// in RAM for half a minute or more. Pulling the stick in that
/// window loses the "saved" document entirely. A document save is a
/// durability contract with the user: when the editor says it is
/// saved, unplugging the stick must never lose it.
pub fn save_editor(ed: &Rc<editor::Editor>, path: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write as _;
    let buf = ed.view.buffer();
    let (s, e) = buf.bounds();
    let mut f = std::fs::File::create(path)?;
    f.write_all(buf.text(&s, &e, true).as_bytes())?;
    // fsync the file payload — cheap for documents, and exactly what
    // distinguishes "written" from "durable".
    f.sync_all()?;
    // A brand-new file is only durable once its directory entry is —
    // fsync the parent as well. Exotic filesystems that reject a
    // directory fsync must not fail the save itself.
    if let Some(parent) = path.parent() {
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

pub fn open_file(w: &adw::ApplicationWindow, tabs: &Rc<Tabs>, set_status: Rc<dyn Fn(String)>) {
    let dlg = gtk4::FileDialog::new();
    let (t, w2) = (tabs.clone(), w.clone());
    dlg.open(
        Some(&w2.clone().upcast::<gtk4::Window>()),
        None::<&gio::Cancellable>,
        move |r| {
            if let Ok(f) = r {
                if let Some(p) = f.path() {
                    load_into_tab(&t, p, set_status.clone());
                }
            }
        },
    );
}

pub fn load_into_tab(tabs: &Rc<Tabs>, path: PathBuf, set_status: Rc<dyn Fn(String)>) {
    if fileio::is_binary(&path) {
        set_status(gettext("Binary file — not opened"));
        return;
    }
    // The tab decision is made NOW, synchronously — an untouched
    // fresh tab is reused exactly once, every further file gets
    // its own tab. Reserving the target before the worker thread
    // starts makes races structurally impossible: three files
    // dropped or opened together always become three tabs.
    let (ed, page) = match tabs::current(tabs) {
        Some((e, p))
            if !*e.dirty.borrow()
                && !*e.reserved.borrow()
                && e.path.borrow().is_none()
                && e.view.buffer().char_count() == 0 =>
        {
            (e, p)
        }
        _ => {
            let cfg = crate::settings::load();
            let (e, p) = tabs::add(tabs, &cfg.font, cfg.word_wrap, cfg.line_numbers);
            let (pc, ed2) = (p.clone(), e.clone());
            *e.on_dirty.borrow_mut() = Box::new(move || {
                tabs::set_dirty_indicator(&pc, *ed2.dirty.borrow());
            });
            let (tt, ss) = (tabs.clone(), set_status.clone());
            *e.on_drop_file.borrow_mut() =
                Box::new(move |pb| load_into_tab(&tt, pb, ss.clone()));
            (e, p)
        }
    };
    *ed.reserved.borrow_mut() = true;
    tabs::retitle(&page, &path);

    let (tx, rx) = std::sync::mpsc::channel::<std::io::Result<fileio::Loaded>>();
    let p2 = path.clone();
    std::thread::spawn(move || {
        let _ = tx.send(fileio::load(&p2));
    });
    let tabs2 = tabs.clone();
    glib::timeout_add_local(Duration::from_millis(60), move || match rx.try_recv() {
        Ok(Ok(loaded)) => {
            editor::set_text(&ed, &loaded.text);
            *ed.imported.borrow_mut() = loaded.imported;
            *ed.path.borrow_mut() = Some(path.clone());
            *ed.reserved.borrow_mut() = false;
            // The user just dropped or opened this file — of course
            // they want to look at it. Dropping three files lands
            // on the last one, exactly as the gesture implies.
            tabs2.view.set_selected_page(&page);
            ed.view.set_editable(!loaded.readonly);
            let lang = path
                .extension()
                .and_then(|e| e.to_str())
                .map(highlight::from_ext)
                .unwrap_or(highlight::Lang::Plain);
            highlight::apply(&ed.view.buffer(), lang);
            set_status(format!("{} {}", gettext("Opened"), path.display()));
            glib::ControlFlow::Break
        }
        Ok(Err(_)) => {
            *ed.reserved.borrow_mut() = false;
            set_status(gettext("Could not open file"));
            glib::ControlFlow::Break
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            *ed.reserved.borrow_mut() = false;
            glib::ControlFlow::Break
        }
    });
}

pub fn save(
    w: &adw::ApplicationWindow,
    tabs: &Rc<Tabs>,
    ask: bool,
    set_status: Rc<dyn Fn(String)>,
) {
    let Some((ed, page)) = tabs::current(tabs) else {
        return;
    };
    if let Some(p) = ed.path.borrow().clone() {
        if !ask && !*ed.imported.borrow() && save_editor(&ed, &p).is_ok() {
            crate::editor::finalize_savepoint(&ed);
            *ed.dirty.borrow_mut() = false;
            tabs::set_dirty_indicator(&page, false);
            set_status(gettext("File saved"));
            return;
        }
        if !ask {
            set_status(gettext("Could not save file"));
            return;
        }
    }
    let dlg = gtk4::FileDialog::new();
    let (t2, w2) = (tabs.clone(), w.clone());
    dlg.save(
        Some(&w2.clone().upcast::<gtk4::Window>()),
        None::<&gio::Cancellable>,
        move |r| {
            if let Ok(f) = r {
                if let Some(p) = f.path() {
                    if let Some((e, pg)) = tabs::current(&t2) {
                        if save_editor(&e, &p).is_ok() {
                            *e.dirty.borrow_mut() = false;
                            *e.path.borrow_mut() = Some(p.clone());
                            *e.imported.borrow_mut() = false;
                            tabs::retitle(&pg, &p);
                            tabs::set_dirty_indicator(&pg, false);
                            set_status(gettext("File saved"));
                        }
                    }
                }
            }
        },
    );
}

pub fn save_all_then_close(tabs: &Rc<tabs::Tabs>, w: &adw::ApplicationWindow) {
    let mut pending = Vec::new();
    for (ed, page) in tabs::all(tabs) {
        if !*ed.dirty.borrow() {
            continue;
        }
        let p = ed.path.borrow().clone();
        match p {
            Some(p) => {
                if save_editor(&ed, &p).is_ok() {
                    *ed.dirty.borrow_mut() = false;
                    tabs::set_dirty_indicator(&page, false);
                }
            }
            None => pending.push((ed, page)),
        }
    }
    if pending.is_empty() {
        w.destroy();
    } else {
        save_pending(w.upcast_ref(), pending);
    }
}

fn save_pending(w: &gtk4::Window, mut pending: Vec<(Rc<editor::Editor>, adw::TabPage)>) {
    let Some((ed, page)) = pending.pop() else {
        w.destroy();
        return;
    };
    let dlg = gtk4::FileDialog::new();
    let w2 = w.clone();
    dlg.save(Some(w), None::<&gio::Cancellable>, move |r| {
        if let Ok(f) = r {
            if let Some(p) = f.path() {
                if save_editor(&ed, &p).is_ok() {
                    *ed.dirty.borrow_mut() = false;
                    tabs::retitle(&page, &p);
                    tabs::set_dirty_indicator(&page, false);
                }
                save_pending(&w2, pending);
            }
        }
        // cancelled → abort the whole close, window stays open
    });
}
