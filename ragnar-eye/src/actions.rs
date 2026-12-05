// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-eye — window actions and their menu models.
//
// The filter menu carries filters and nothing else: "Speichern
// unter" never belonged there and now lives in its own document
// section below — and the structure is ready for the filter
// categories that are planned.

use crate::{canvas::Canvas, decode, dialogs, filters, loader, state::State};
use gtk4::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;

/// Filter actions + revert, wired on the window. Filters always
/// start from the untouched original; revert shares it back with
/// zero copying through the Rc.
pub fn install_filters(win: &gtk4::ApplicationWindow, state: &Rc<State>, canvas: &Rc<Canvas>) {
    for (id, _) in filters::FILTERS {
        let act = gtk4::gio::SimpleAction::new(&format!("filter-{id}"), None);
        let state = state.clone();
        let canvas = canvas.clone();
        let name = id.to_string();
        act.connect_activate(move |_, _| {
            if let Some(orig) = state.orig.borrow().as_ref() {
                let mut img = decode::Decoded {
                    width: orig.width,
                    height: orig.height,
                    rgba: orig.rgba.clone(),
                };
                filters::apply(&name, &mut img);
                let img = Rc::new(img);
                canvas.show(&img);
                *state.decoded.borrow_mut() = Some(img);
                state.dirty.set(true);
            }
        });
        win.add_action(&act);
    }
    let revert = gtk4::gio::SimpleAction::new("revert", None);
    {
        let state = state.clone();
        let canvas = canvas.clone();
        revert.connect_activate(move |_, _| {
            let img = state.orig.borrow().clone();
            if let Some(img) = img {
                canvas.show(&img);
                *state.decoded.borrow_mut() = Some(img);
                state.dirty.set(false);
            }
        });
    }
    win.add_action(&revert);
    // Save action — same FileDialog path the dirty prompt uses.
    let save = gtk4::gio::SimpleAction::new("save-as", None);
    {
        let state = state.clone();
        let win2 = win.clone();
        save.connect_activate(move |_, _| loader::save_as(&win2, &state, |_| {}));
    }
    win.add_action(&save);
}

/// The header-bar menu model: the filters, and nothing but the
/// filters. Categories can later become their own sections here.
pub fn build_menu() -> gtk4::gio::Menu {
    let filter_section = gtk4::gio::Menu::new();
    for (id, label) in filters::FILTERS {
        filter_section.append(
            Some(crate::i18n::tr(label).as_str()),
            Some(format!("win.filter-{id}").as_str()),
        );
    }
    filter_section.append(
        Some(crate::i18n::tr("Original").as_str()),
        Some("win.revert"),
    );
    // The Filter menu holds filters and nothing else — "Speichern
    // unter" lives in the right-click context menu instead, where
    // document actions belong.
    filter_section
}

/// Context-menu actions: wallpaper, properties, permanent delete.
/// The delete is permanent by deliberate design — the confirmation
/// dialog IS the safety net, there is no trash indirection.
pub fn install_context(
    win: &gtk4::ApplicationWindow,
    state: &Rc<State>,
    status: &gtk4::Label,
    load: &Rc<dyn Fn(PathBuf)>,
) {
    // ragnar-wallpaper watches the standard GNOME background keys
    // and respawns swaybg — just write the URI.
    let wp = gtk4::gio::SimpleAction::new("set-wallpaper", None);
    {
        let state = state.clone();
        let status = status.clone();
        wp.connect_activate(move |_, _| {
            let p = state.current.borrow().clone();
            let uri = format!("file://{}", p.to_string_lossy());
            let s = gtk4::gio::Settings::new("org.gnome.desktop.background");
            s.set_string("picture-uri", &uri).ok();
            s.set_string("picture-options", "zoom").ok();
            status.set_text(&crate::i18n::tr("Hintergrund gesetzt"));
        });
    }
    win.add_action(&wp);

    let props = gtk4::gio::SimpleAction::new("properties", None);
    {
        let state = state.clone();
        let win2 = win.clone();
        props.connect_activate(move |_, _| dialogs::show_properties(&win2, &state));
    }
    win.add_action(&props);

    let delete = gtk4::gio::SimpleAction::new("delete-permanently", None);
    {
        let state = state.clone();
        let win2 = win.clone();
        let load = load.clone();
        delete.connect_activate(move |_, _| {
            let p = state.current.borrow().clone();
            let files = state.dir_files.borrow().clone();
            let next = files
                .iter()
                .position(|x| *x == p)
                .and_then(|i| files.get(i + 1).or_else(|| files.get(i.wrapping_sub(1))))
                .cloned();
            let dlg = gtk4::AlertDialog::builder()
                .message(crate::i18n::tr("Bild endgültig löschen?"))
                .detail(p.file_name().and_then(|n| n.to_str()).unwrap_or("?"))
                .buttons(vec![
                    crate::i18n::tr("Abbrechen"),
                    crate::i18n::tr("Löschen"),
                ])
                .cancel_button(0)
                .default_button(0)
                .build();
            let load2 = load.clone();
            dlg.choose(Some(&win2), gtk4::gio::Cancellable::NONE, move |r| {
                if r == Ok(1) {
                    let _ = std::fs::remove_file(&p);
                    if let Some(n) = next {
                        load2(n);
                    }
                }
            });
        });
    }
    win.add_action(&delete);
}

/// The right-click menu model.
pub fn context_menu() -> gtk4::gio::Menu {
    let ctx = gtk4::gio::Menu::new();
    ctx.append(
        Some(crate::i18n::tr("Als Hintergrund festlegen").as_str()),
        Some("win.set-wallpaper"),
    );
    ctx.append(
        Some(crate::i18n::tr("Speichern unter").as_str()),
        Some("win.save-as"),
    );
    ctx.append(
        Some(crate::i18n::tr("Eigenschaften").as_str()),
        Some("win.properties"),
    );
    ctx.append(
        Some(crate::i18n::tr("Endgültig löschen").as_str()),
        Some("win.delete-permanently"),
    );
    ctx
}
