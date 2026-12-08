// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! The main window: header bar with the archive actions, the
//! drill-down entries view, a status bar speaking the archive
//! truth. Owns open/reload logic; the action dialogs live in
//! their own modules.

use super::entries_view::{self, EntriesView};
use super::sidebar::{self, Sidebar};
use super::state::State;
use crate::backend::entries as ent;
use crate::backend::list::{list_archive, ListError};
use crate::i18n::tr;
use gtk4::glib;
use gtk4::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;

/// The assembled main window with everything actions need —
/// buttons are real fields, never re-discovered by widget walking.
pub struct MainWindow {
    pub window: gtk4::Window,
    pub state: Rc<State>,
    pub view: Rc<EntriesView>,
    pub sidebar: Rc<Sidebar>,
    pub status: gtk4::Label,
    pub breadcrumb: gtk4::Label,
    pub up_btn: gtk4::Button,
    /// Actions that need an open archive — enabled in finish_open.
    pub archive_actions: Vec<gtk4::Button>,
}

/// Build and present the window; `open` is an optional archive path
/// from the command line or the MIME association.
pub fn spawn(app: &gtk4::Application, open: Option<PathBuf>) {
    let state = State::new();
    let view = Rc::new(entries_view::build());

    // -- Header bar with the action set ----------------------------------
    let header = gtk4::HeaderBar::new();
    let new_btn = tool_button("document-new-symbolic", &tr("New"));
    let open_btn = tool_button("document-open-symbolic", &tr("Open"));
    let extract_btn = tool_button("archive-extract-symbolic", &tr("Extract"));
    let test_btn = tool_button("emblem-ok-symbolic", &tr("Test"));
    let add_btn = tool_button("list-add-symbolic", &tr("Add"));
    let delete_btn = tool_button("edit-delete-symbolic", &tr("Delete"));
    let archive_actions = vec![
        extract_btn.clone(),
        test_btn.clone(),
        add_btn.clone(),
        delete_btn.clone(),
    ];
    for b in &archive_actions {
        b.set_sensitive(false);
    }
    header.pack_start(&new_btn);
    header.pack_start(&open_btn);
    header.pack_start(&extract_btn);
    header.pack_start(&test_btn);
    header.pack_start(&add_btn);
    header.pack_start(&delete_btn);
    // Info button on the far right — version, authorship, license.
    let info_btn = gtk4::Button::from_icon_name("help-about-symbolic");
    info_btn.set_tooltip_text(Some(&tr("About")));
    header.pack_end(&info_btn);

    // -- Location row: up button plus breadcrumb --------------------------
    let up_btn = gtk4::Button::from_icon_name("go-up-symbolic");
    up_btn.set_sensitive(false);
    up_btn.set_tooltip_text(Some(&tr("Up one level")));
    let breadcrumb = gtk4::Label::new(Some("/"));
    breadcrumb.set_xalign(0.0);
    breadcrumb.set_hexpand(true);
    let loc_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    loc_box.set_margin_top(6);
    loc_box.set_margin_start(10);
    loc_box.set_margin_end(10);
    loc_box.append(&up_btn);
    loc_box.append(&breadcrumb);

    let status = gtk4::Label::new(Some(&tr("No archive open")));
    status.set_xalign(0.0);
    status.set_margin_top(4);
    status.set_margin_bottom(4);
    status.set_margin_start(10);
    status.add_css_class("dim-label");

    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    content.append(&loc_box);
    content.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
    content.append(&view.widget);
    content.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
    content.append(&status);
    content.set_hexpand(true);

    // Hierarchical lazy tree beside the content: only expanded
    // branches exist as rows, so even a kernel source with its
    // thousand folders costs a handful of widgets.
    let sidebar = sidebar::build();
    let paned = gtk4::Paned::new(gtk4::Orientation::Horizontal);
    paned.set_start_child(Some(&sidebar.widget));
    paned.set_end_child(Some(&content));
    paned.set_position(210);
    paned.set_resize_start_child(false);
    paned.set_shrink_start_child(false);

    let layout = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    layout.append(&paned);

    let window = gtk4::Window::builder()
        .application(app)
        .title(tr("Archive Manager"))
        .default_width(960)
        .default_height(620)
        .build();
    window.set_titlebar(Some(&header));
    window.set_child(Some(&layout));

    let main = Rc::new(MainWindow {
        window,
        state,
        view,
        sidebar,
        status,
        breadcrumb,
        up_btn,
        archive_actions,
    });

    {
        let win = main.window.clone();
        info_btn.connect_clicked(move |_| {
            super::about::show(&win);
        });
    }
    wire(&main, &new_btn, &open_btn, &extract_btn, &test_btn, &add_btn, &delete_btn);
    wire_drop(&main);
    wire_context(&main);
    wire_cleanup(&main);
    wire_mouse_nav(&main);
    main.window.present();

    if let Some(path) = open {
        open_archive(main.clone(), path);
    }

    // Self-test hook (FULLA_SELFTEST=1): after one second, activate
    // the "sub" row exactly the way a double-click does — the same
    // signal path, no mouse. Exists solely so the navigation hang
    // can be reproduced inside a debugger without user input.
    if std::env::var("FULLA_SELFTEST").is_ok() {
        let main2 = main.clone();
        gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(1000), move || {
            let mut idx = 0i32;
            while let Some(row) = main2.view.list.row_at_index(idx) {
                let is_sub = main2
                    .view
                    .rows
                    .borrow()
                    .get(idx as usize)
                    .map(|p| p.trim_end_matches('/') == "sub")
                    .unwrap_or(false);
                if is_sub {
                    eprintln!("SELFTEST: aktiviere zeile {idx} (sub)");
                    row.activate();
                    eprintln!("SELFTEST: aktivierung abgeschlossen");
                    break;
                }
                idx += 1;
            }
        });
    }
    // Loop reproduction (FULLA_SELFTEST_LOOP=1): navigates back and
    // forth through the REAL activation path — the exact gesture
    // sequence that froze the app for the user, no mouse needed.
    if std::env::var("FULLA_SELFTEST_LOOP").is_ok() {
        let main2 = main.clone();
        let tick = std::cell::Cell::new(0u32);
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(90), move || {
            let n = tick.get();
            tick.set(n + 1);
            if n > 600 {
                eprintln!("SELFTEST-LOOP: 600 iterationen ohne haenger — sauber");
                return gtk4::glib::ControlFlow::Break;
            }
            if n % 2 == 0 {
                // Activate the first directory row — the drill-in.
                let mut idx = 0i32;
                while let Some(row) = main2.view.list.row_at_index(idx) {
                    let is_dir = main2
                        .view
                        .rows
                        .borrow()
                        .get(idx as usize)
                        .map(|p| p.ends_with('/'))
                        .unwrap_or(false);
                    if is_dir {
                        row.activate();
                        break;
                    }
                    idx += 1;
                }
            } else if main2.up_btn.is_sensitive() {
                main2.up_btn.activate();
            }
            gtk4::glib::ControlFlow::Continue
        });
    }
}

/// A header-bar button with icon above label — the shape archive
/// tools and file managers share, instead of bare text rows.
fn tool_button(icon: &str, label: &str) -> gtk4::Button {
    let btn = gtk4::Button::new();
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    vbox.append(&gtk4::Image::from_icon_name(icon));
    let l = gtk4::Label::new(Some(label));
    l.add_css_class("caption");
    vbox.append(&l);
    btn.set_child(Some(&vbox));
    btn.set_tooltip_text(Some(label));
    btn
}

/// Wire every button and gesture to its action module.
fn wire(
    main: &Rc<MainWindow>,
    new_btn: &gtk4::Button,
    open_btn: &gtk4::Button,
    extract_btn: &gtk4::Button,
    test_btn: &gtk4::Button,
    add_btn: &gtk4::Button,
    delete_btn: &gtk4::Button,
) {
    // Double-click drills into directories.
    {
        let main = main.clone();
        let list = main.view.list.clone();
        list.connect_row_activated(move |_, row| {
            let idx = row.index();
            if idx < 0 {
                return;
            }
            let rows = main.view.rows.borrow();
            let Some(path) = rows.get(idx as usize).cloned() else {
                return;
            };
            drop(rows);
            let is_dir = main
                .state
                .entries
                .borrow()
                .iter()
                .any(|e| e.path == path && e.is_dir)
                || path.ends_with('/');
            if is_dir {
                // Never rebuild the widget tree inside the signal
                // that is still being processed — deferring the
                // navigation to a clean main-loop pass breaks the
                // whole reentrancy class, whatever GTK's exact
                // signal ordering turns out to be.
                let main2 = main.clone();
                let folder = path.trim_end_matches('/').to_string();
                gtk4::glib::idle_add_local_once(move || {
                    enter_folder(&main2, &folder);
                });
            } else {
                // Files open in the system's default application —
                // staged through the session cache, never hand-
                // picked by fulla. The streaming preview stays
                // available in the right-click menu.
                if let Some(archive) = main.state.archive.borrow().clone() {
                    let pw = main.state.password.borrow().clone();
                    let status = main.status.clone();
                    let status2 = main.status.clone();
                    super::open_default::open_with_default(archive, path, pw, move |e| {
                        status.set_label(&format!("{}: {e}", tr("Cannot open archive")));
                    }, move |s| {
                        status2.set_label(&s);
                    });
                }
            }
        });
    }
    // Up button walks one level back.
    {
        let main = main.clone();
        let up = main.up_btn.clone();
        up.connect_clicked(move |_| {
            let loc = main.state.location.borrow().clone();
            let parent = ent::parent(&loc).to_string();
            enter_folder(&main, &parent);
        });
    }
    // Tree interaction: a click on a row navigates there; the
    // chevron branches expand through a second activation while
    // standing still — the row rebuild shows or hides one level.
    // Expanded paths live in the sidebar itself and survive every
    // rebuild, so nothing the user opened ever collapses away.
    {
        let list = main.sidebar.list.clone();
        let main = main.clone();
        list.connect_row_activated(move |_l, row| {
            let path = sidebar::row_path(row);
            // Toggle expansion for branches, always navigate —
            // both truths in one click keeps the gesture simple.
            {
                let mut ex = main.sidebar.expanded.borrow_mut();
                if !ex.remove(&path) {
                    ex.insert(path.clone());
                }
            }
            let m = main.clone();
            enter_folder(&m, &path);
        });
    }

    // Close protection: a write in flight must never die with the
    // window. First close attempt with unfinished writes is
    // inhibited — pending edits flush at full speed, the status
    // says what is happening, and the window closes itself the
    // moment the last write lands. Closing with nothing pending
    // costs exactly nothing.
    {
        let win_host = main.window.clone();
        let main = main.clone();
        win_host.connect_close_request(move |win| {
            if super::open_default::writes_outstanding() == 0 {
                return gtk4::glib::Propagation::Proceed;
            }
            super::open_default::expedite_pending();
            main.status
                .set_label(&tr("Finishing archive writes before closing…"));
            let win2 = win.clone();
            gtk4::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                if super::open_default::writes_outstanding() == 0 {
                    win2.close();
                    return gtk4::glib::ControlFlow::Break;
                }
                gtk4::glib::ControlFlow::Continue
            });
            gtk4::glib::Propagation::Stop
        });
    }

    // Open dialog.
    {
        let main = main.clone();
        open_btn.connect_clicked(move |_| {
            let fd = gtk4::FileDialog::builder().title(tr("Open archive")).build();
            let main = main.clone();
            let win = main.window.clone();
            fd.open(Some(&win), gtk4::gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        open_archive(main.clone(), path);
                    }
                }
            });
        });
    }
    {
        let main = main.clone();
        new_btn.connect_clicked(move |_| {
            super::create_dialog::spawn(&main);
        });
    }
    {
        let main = main.clone();
        extract_btn.connect_clicked(move |_| {
            super::extract_dialog::spawn(&main);
        });
    }
    {
        let main = main.clone();
        test_btn.connect_clicked(move |_| {
            super::actions::test_archive(&main);
        });
    }
    {
        let main = main.clone();
        add_btn.connect_clicked(move |_| {
            super::actions::add_files(&main);
        });
    }
    {
        let main = main.clone();
        delete_btn.connect_clicked(move |_| {
            super::actions::delete_selected(&main);
        });
    }
}

/// Wire the drop target: files dragged onto the window land in the
/// open archive — the incoming direction of drag and drop. The
/// outgoing direction (drag entries out) needs extraction staging
/// and is documented as pending in the TODO.
fn wire_drop(main: &Rc<MainWindow>) {
    // gtk4-rs 0.9 DropTarget accepts exactly ONE type — so every
    // shape file drags actually arrive in gets its own controller:
    // GTK4-native FileList, a single file, plain uri-list strings.
    // All three land in the same ingest path.
    for typ in [
        gtk4::gdk::FileList::static_type(),
        gtk4::gio::File::static_type(),
        glib::types::Type::STRING,
    ] {
        let drop = gtk4::DropTarget::new(typ, gtk4::gdk::DragAction::COPY);
        let main2 = main.clone();
        drop.connect_drop(move |_, value, _, _| {
            let mut paths: Vec<PathBuf> = Vec::new();
            if let Ok(list) = value.get::<gtk4::gdk::FileList>() {
                paths.extend(list.files().iter().filter_map(|f| f.path()));
            } else if let Ok(file) = value.get::<gtk4::gio::File>() {
                if let Some(p) = file.path() {
                    paths.push(p);
                }
            } else if let Ok(text) = value.get::<String>() {
                // String drops arrive in BOTH shapes depending on
                // the source and how the payload crossed the wire:
                // file:// URIs (uri-list convention) and bare
                // absolute paths — GTK serializes dragged files as
                // plain path text for STRING targets. Accept both;
                // anything else is not a file path and ignored.
                // Percent-decoding covers the common space case,
                // full URI parsing is overkill here.
                for line in text.lines() {
                    let line = line.trim_end_matches('\r').trim();
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    if let Some(rest) = line.strip_prefix("file://") {
                        paths.push(PathBuf::from(rest.replace("%20", " ")));
                    } else if line.starts_with('/') {
                        paths.push(PathBuf::from(line));
                    }
                }
            }
            if paths.is_empty() {
                return false;
            }
            if main2.state.archive.borrow().is_none() {
                // No archive open: the drop IS the intent to pack —
                // start the create flow with exactly these files.
                super::create_dialog::spawn_with_files(&main2, paths);
                return true;
            }
            add_paths(&main2, paths);
            true
        });
        // Attached to the window, not the entries list: an empty
        // archive view collapses the list to zero height, so drops
        // onto the empty window would miss it entirely. The event
        // bubbles up from whatever the pointer hovers — rows and
        // bare background alike — so one controller covers both
        // the empty state and a filled archive.
        main.window.add_controller(drop);
    }
}

/// Wire mouse navigation buttons: the thumb back-button (button 8)
/// walks one level up, exactly like file manager users expect.
fn wire_mouse_nav(main: &Rc<MainWindow>) {
    let click = gtk4::GestureClick::new();
    click.set_button(8);
    let main2 = main.clone();
    click.connect_pressed(move |_, _n, _, _| {
        let loc = main2.state.location.borrow().clone();
        if !loc.is_empty() {
            let parent = ent::parent(&loc).to_string();
            enter_folder(&main2, &parent);
        }
    });
    main.window.add_controller(click);
}

/// Add concrete paths to the open archive — shared by the picker
/// action and the drop target.
pub fn add_paths(main: &Rc<MainWindow>, paths: Vec<PathBuf>) {
    let Some(archive) = main.state.archive.borrow().clone() else {
        return;
    };
    let password = main.state.password.borrow().clone();
    let archive2 = archive.clone();
    let main2 = main.clone();
    super::progress_window::launch(
        &main.window,
        &tr("Adding files"),
        move |tx, cancel| {
            crate::backend::update::run_add(archive, paths, password, tx, cancel);
        },
        move |res| {
            if res.is_ok() {
                open_archive(main2.clone(), archive2.clone());
            }
        },
    );
}

/// Wire the right-click gesture: pressing the secondary button on
/// a row selects it and pops the entry menu at the pointer.
fn wire_context(main: &Rc<MainWindow>) {
    let click = gtk4::GestureClick::new();
    click.set_button(3);
    let main2 = main.clone();
    click.connect_pressed(move |gesture, _n, x, y| {
        let Some(widget) = gesture.widget() else { return };
        // Which row sits under the pointer?
        let mut idx = 0u32;
        let mut hit: Option<i32> = None;
        while let Some(row) = main2.view.list.row_at_index(idx as i32) {
            let alloc = row.allocation();
            if y >= alloc.y() as f64 && y < (alloc.y() + alloc.height()) as f64 {
                hit = Some(idx as i32);
                // Select what was right-clicked — actions and menu
                // then speak of the same entries.
                main2.view.list.unselect_all();
                main2.view.list.select_row(Some(&row));
                break;
            }
            idx += 1;
        }
        let Some(row_idx) = hit else { return };
        let member = main2.view.rows.borrow().get(row_idx as usize).cloned();
        if let Some(member) = member {
            super::context_menu::pop(&main2, &member, x, y);
        }
        let _ = widget;
    });
    main.view.list.add_controller(click);
}

/// Wire the staging cleanup: when the window dies, its extracted
/// temp files die with it.
fn wire_cleanup(main: &Rc<MainWindow>) {
    main.window.connect_close_request(|_| {
        super::open_default::cleanup();
        glib_propagate()
    });
}

/// glib re-export shim — close requests must propagate.
fn glib_propagate() -> gtk4::glib::Propagation {
    gtk4::glib::Propagation::Proceed
}

/// Drill into an in-archive folder and refresh everything visible.
pub fn enter_folder(main: &Rc<MainWindow>, folder: &str) {
    *main.state.location.borrow_mut() = folder.to_string();
    entries_view::show_folder(&main.view, &main.state.entries.borrow(), folder);
    sidebar::refresh(&main.sidebar, &main.state.entries.borrow(), folder);

    let display = if folder.is_empty() {
        "/".to_string()
    } else {
        format!("/{folder}")
    };
    main.breadcrumb.set_label(&display);
    main.up_btn.set_sensitive(!folder.is_empty());
}

/// Open an archive file — always on a worker thread. Reading a
/// compressed tar means decompressing the whole stream once, which
/// is seconds of work for big archives: doing that on the main loop
/// would freeze the window dead. The UI shows an honest loading
/// state instead and wires the result back when it arrives.
pub fn open_archive(main: Rc<MainWindow>, path: PathBuf) {
    // Loading state: empty view, honest status, actions asleep.
    entries_view::show_folder(&main.view, &[], "");
    *main.state.entries.borrow_mut() = Vec::new();
    *main.state.archive.borrow_mut() = None;
    for b in &main.archive_actions {
        b.set_sensitive(false);
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    main.status
        .set_label(&format!("{name} — {}", tr("reading archive…")));
    main.window
        .set_title(Some(&format!("{name} — {}", tr("Archive Manager"))));

    let remembered = main.state.password.borrow().clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = list_archive(&path, remembered.as_deref());
        let _ = tx.send((path, result));
    });

    // Poll the worker non-blockingly; when the listing is in,
    // finish opening exactly as before.
    let rx = std::cell::RefCell::new(rx);
    let main_rc = std::cell::RefCell::new(main.clone());
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
        let Ok((path, result)) = rx.borrow_mut().try_recv() else {
            return gtk4::glib::ControlFlow::Continue;
        };
        let main = main_rc.borrow().clone();
        match result {
            Ok(entries) => finish_open(main, path, entries),
            Err(ListError::PasswordRequired) | Err(ListError::WrongPassword) => {
                let main2 = main.clone();
                super::password_dialog::ask(&main.window, move |pw| {
                    let Some(pw) = pw else { return };
                    *main2.state.password.borrow_mut() = Some(pw.clone());
                    // Retry through the same async path — never on
                    // the main loop, however fast it might be.
                    open_archive(main2.clone(), path.clone());
                });
            }
            Err(ListError::Failed(msg)) => {
                main.status
                    .set_label(&format!("{}: {msg}", tr("Cannot open archive")));
            }
        }
        gtk4::glib::ControlFlow::Break
    });
}

/// Common tail of a successful open: adopt the entries, reset the
/// location, refresh view and status truthfully.
fn finish_open(
    main: Rc<MainWindow>,
    path: PathBuf,
    entries: Vec<crate::backend::entries::Entry>,
) {
    // One index per archive: the tree reads it at constant cost
    // per row from here on, never rescanning the entry list.
    *main.sidebar.index.borrow_mut() = super::sidebar::build_index(&entries);
    let count = entries.iter().filter(|e| !e.is_dir).count();
    let total: u64 = entries.iter().map(|e| e.size).sum();
    *main.state.entries.borrow_mut() = entries;
    *main.state.archive.borrow_mut() = Some(path.clone());
    enter_folder(&main, "");
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    main.window
        .set_title(Some(&format!("{name} — {}", tr("Archive Manager"))));
    main.status.set_label(&format!(
        "{} — {}: {} · {}",
        name,
        tr("Files"),
        count,
        entries_view::human_size(total)
    ));
    for b in &main.archive_actions {
        b.set_sensitive(true);
    }
}
