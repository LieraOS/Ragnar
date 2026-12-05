// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-eye — the application window: assembly and wiring only.
//
// Classic three-pane layout: directory tree left, image canvas
// center, thumbnail strip right. Everything with substance lives
// in its own module — state.rs, loader.rs, actions.rs, dialogs.rs.

use crate::{actions, browser::Browser, canvas::Canvas, dialogs, loader, state::State, thumbs::Thumbs};
use gtk4::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;

/// Build and show the window, opening `start` if given.
pub fn run(app: &gtk4::Application, start: Option<PathBuf>) {
    let win = gtk4::ApplicationWindow::builder()
        .application(app)
        .title("Ragnar Eye")
        .default_width(1200)
        .default_height(800)
        .build();

    let state = State::new(&start);

    // --- panes -------------------------------------------------------------
    let canvas = Canvas::new();
    let status = gtk4::Label::new(None);
    status.set_xalign(0.0);
    status.set_margin_start(6);
    status.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let do_load = loader::make_loader(&state, &status);

    // Dirty-aware load: unsaved filter edits prompt first — Save,
    // Discard or Cancel — instead of silently swallowing them.
    let load: Rc<dyn Fn(PathBuf)> = {
        let state = state.clone();
        let win = win.clone();
        Rc::new(move |p: PathBuf| {
            if !state.dirty.get() {
                do_load(p);
                return;
            }
            let detail = state
                .current
                .borrow()
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?")
                .to_string();
            let state = state.clone();
            let do_load = do_load.clone();
            let parent = win.clone();
            // The target travels in a takeable slot: the save path
            // consumes it inside a nested callback, the discard path
            // directly — only one ever fires, but the types cannot
            // know that.
            let target = Rc::new(std::cell::RefCell::new(Some(p)));
            let target2 = target.clone();
            let win_c = win.clone();
            dialogs::ask_unsaved(&parent, &detail, move |choice| match choice {
                dialogs::SAVE => {
                    let win2 = win_c.clone();
                    let state2 = state.clone();
                    let do_load2 = do_load.clone();
                    loader::save_as(&win2, &state2, move |ok| {
                        if ok {
                            if let Some(p) = target2.borrow_mut().take() {
                                do_load2(p);
                            }
                        }
                    });
                }
                dialogs::DISCARD => {
                    state.dirty.set(false);
                    if let Some(p) = target.borrow_mut().take() {
                        do_load(p);
                    }
                }
                _ => {}
            });
        })
    };

    let load2 = load.clone();
    let thumbs = Thumbs::new(Rc::new(move |p: PathBuf| load2(p)));
    let load3 = load.clone();
    let thumbs2 = thumbs.clone();
    let browser = Browser::new(
        &start
            .clone()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| std::path::PathBuf::from("/")),
        Rc::new(move |dir: PathBuf| {
            // Picking a directory in the tree shows its first
            // image — and repopulates the thumbnail strip.
            thumbs2.load_dir(&dir, std::path::Path::new(""));
            if let Some(first) = loader::dir_files(&dir).first() {
                load3(first.clone());
            }
        }),
    );
    // Open the tree path to the opened file so the user sees
    // where they are in the filesystem.
    if let Some(dir) = start.as_ref().and_then(|p| p.parent()) {
        browser.expand_to(dir);
    }

    // --- header bar: menu + actions ----------------------------------------
    let menubtn = gtk4::MenuButton::builder()
        .label(crate::i18n::tr("Filter"))
        .menu_model(&actions::build_menu())
        .build();
    let header = gtk4::HeaderBar::new();
    header.pack_end(&menubtn);
    win.set_titlebar(Some(&header));

    actions::install_filters(&win, &state, &canvas);
    actions::install_context(&win, &state, &status, &load);

    // Right-click gesture on the canvas → popover at pointer.
    let pop = gtk4::PopoverMenu::from_model(Some(&actions::context_menu()));
    pop.set_parent(&canvas.area);
    pop.set_has_arrow(false);
    let click = gtk4::GestureClick::new();
    click.set_button(3);
    {
        let pop = pop.clone();
        click.connect_pressed(move |_, _, x, y| {
            pop.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            pop.popup();
        });
    }
    canvas.area.add_controller(click);

    // --- assemble panes -----------------------------------------------------
    let panes = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    panes.append(&browser.widget);
    panes.append(&canvas.area);
    panes.append(&thumbs.widget);
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    vbox.append(&panes);
    vbox.append(&status);
    panes.set_vexpand(true);
    win.set_child(Some(&vbox));

    // --- keybinds -----------------------------------------------------------
    let keys = gtk4::EventControllerKey::new();
    {
        let state = state.clone();
        let canvas = canvas.clone();
        let load = load.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            let files = state.dir_files.borrow();
            let cur = state.current.borrow().clone();
            let idx = files.iter().position(|p| *p == cur);
            let step = |delta: isize| -> Option<PathBuf> {
                idx.and_then(|i| {
                    files
                        .get((i as isize + delta).rem_euclid(files.len() as isize) as usize)
                        .cloned()
                })
            };
            match key {
                gtk4::gdk::Key::Left | gtk4::gdk::Key::Page_Up => {
                    if let Some(p) = step(-1) {
                        load(p);
                    }
                }
                gtk4::gdk::Key::Right | gtk4::gdk::Key::Page_Down | gtk4::gdk::Key::space => {
                    if let Some(p) = step(1) {
                        load(p);
                    }
                }
                gtk4::gdk::Key::_0 | gtk4::gdk::Key::F => canvas.fit_to_window(),
                gtk4::gdk::Key::_1 => canvas.actual_size(),
                gtk4::gdk::Key::plus | gtk4::gdk::Key::equal => canvas.zoom_step(1.25),
                gtk4::gdk::Key::minus => canvas.zoom_step(0.8),
                _ => return gtk4::glib::Propagation::Proceed,
            }
            gtk4::glib::Propagation::Stop
        });
    }
    win.add_controller(keys);

    // --- decode results arrive on the main loop -----------------------------
    {
        let state = state.clone();
        let canvas = canvas.clone();
        let status = status.clone();
        let thumbs = thumbs.clone();
        // Poll the channel on a timer, NOT on idle: a Continue
        // idle source spins the main loop at 100 % of a core.
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
            let rx = state.rx.borrow();
            for (gen, path, res) in rx.try_iter() {
                if gen != state.gen.load(std::sync::atomic::Ordering::SeqCst) {
                    continue; // stale decode from an older selection
                }
                match res {
                    Ok(d) => {
                        status.set_text(&format!(
                            "{}/{} — {}×{}",
                            path.parent()
                                .map(|d| d.to_string_lossy().to_string())
                                .unwrap_or_default(),
                            path.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                            d.width,
                            d.height
                        ));
                        let shared = Rc::new(d);
                        canvas.show(&shared);
                        *state.orig.borrow_mut() = Some(shared.clone());
                        *state.decoded.borrow_mut() = Some(shared);
                        state.dirty.set(false);
                        if let Some(dir) = path.parent() {
                            let files = loader::dir_files(dir);
                            *state.dir_files.borrow_mut() = files;
                            thumbs.load_dir(dir, &path);
                            loader::preload_neighbors(&state, &path);
                        }
                    }
                    Err(e) => status.set_text(&format!(
                        "{}: {}",
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                        e
                    )),
                }
            }
            gtk4::glib::ControlFlow::Continue
        });
    }

    // Closing with unsaved edits → same shared prompt as switching.
    // Inhibit the close, decide asynchronously, then destroy.
    {
        let state = state.clone();
        let win2 = win.clone();
        win.connect_close_request(move |_| {
            if !state.dirty.get() {
                return gtk4::glib::Propagation::Proceed;
            }
            let state = state.clone();
            let win3 = win2.clone();
            dialogs::ask_unsaved(&win2, "", move |choice| match choice {
                dialogs::SAVE => {
                    let win5 = win3.clone();
                    loader::save_as(&win3, &state, move |ok| {
                        if ok {
                            win5.destroy();
                        }
                    });
                }
                dialogs::DISCARD => win3.destroy(),
                _ => {}
            });
            gtk4::glib::Propagation::Stop
        });
    }

    win.present();
    if let Some(p) = start {
        load(p);
    }
}
