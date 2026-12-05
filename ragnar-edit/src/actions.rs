//! Ragnar Edit — GPL-3.0-or-later, Copyright (C) 2026 Jörg Schröder
//!
//! Window actions, accelerators, file open/save plumbing and zoom.

use gettextrs::gettext;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::editor;
use crate::highlight;
use crate::install_font_css;
use crate::finddlg;
use crate::print;
use crate::search;
use crate::settings::Settings;
use crate::settingsdlg;
use crate::tabs::{self, Tabs};


pub fn wire_actions(
    w: &adw::ApplicationWindow,
    app: &adw::Application,
    tabs: &Rc<Tabs>,
    settings: &Rc<RefCell<Settings>>,
    new_tab: &Rc<dyn Fn() -> adw::TabPage>,
    set_status: &Rc<dyn Fn(String)>,
    on_lang: &Rc<dyn Fn()>,
) {
    let add = |name: &str, accels: &[&str], f: Rc<dyn Fn()>| {
        let a = gio::SimpleAction::new(name, None);
        a.connect_activate(move |_, _| f());
        w.add_action(&a);
        if !accels.is_empty() {
            app.set_accels_for_action(&format!("win.{name}"), accels);
        }
    };
    let (t, st, nt) = (tabs.clone(), set_status.clone(), new_tab.clone());
    add(
        "new",
        &["<Ctrl>n"],
        Rc::new(move || {
            nt();
            let _ = &t;
            st(gettext("New document"));
        }),
    );
    let (t, w2, st) = (tabs.clone(), w.clone(), set_status.clone());
    add(
        "open",
        &["<Ctrl>o"],
        Rc::new(move || crate::fileops::open_file(&w2, &t, st.clone())),
    );
    let (t, w2, st) = (tabs.clone(), w.clone(), set_status.clone());
    add(
        "save",
        &["<Ctrl>s"],
        Rc::new(move || crate::fileops::save(&w2, &t, false, st.clone())),
    );
    let (t, w2, st) = (tabs.clone(), w.clone(), set_status.clone());
    add(
        "save-as",
        &["<Ctrl><Shift>s"],
        Rc::new(move || crate::fileops::save(&w2, &t, true, st.clone())),
    );
    let (t, w2) = (tabs.clone(), w.clone());
    add(
        "print",
        &["<Ctrl>p"],
        Rc::new(move || {
            if let Some((ed, page)) = tabs::current(&t) {
                let buf = ed.view.buffer();
                let (s, e) = buf.bounds();
                print::run(
                    &w2.clone().upcast(),
                    buf.text(&s, &e, true).to_string(),
                    page.title().as_str(),
                );
            }
        }),
    );
    let w2 = w.clone();
    add("quit", &["<Ctrl>q"], Rc::new(move || w2.close()));
    let t = tabs.clone();
    add(
        "undo",
        &["<Ctrl>z"],
        Rc::new(move || {
            if let Some((e, _)) = tabs::current(&t) {
                editor::undo(&e);
            }
        }),
    );
    let t = tabs.clone();
    add(
        "redo",
        &["<Ctrl>y"],
        Rc::new(move || {
            if let Some((e, _)) = tabs::current(&t) {
                editor::redo(&e);
            }
        }),
    );
    let t = tabs.clone();
    add(
        "cut",
        &["<Ctrl>x"],
        Rc::new(move || {
            if let Some((e, _)) = tabs::current(&t) {
                e.view.clipboard();
                let b = e.view.buffer();
                b.cut_clipboard(&e.view.clipboard(), e.view.is_editable());
            }
        }),
    );
    let t = tabs.clone();
    add(
        "copy",
        &["<Ctrl>c"],
        Rc::new(move || {
            if let Some((e, _)) = tabs::current(&t) {
                e.view.buffer().copy_clipboard(&e.view.clipboard());
            }
        }),
    );
    let t = tabs.clone();
    add(
        "paste",
        &["<Ctrl>v"],
        Rc::new(move || {
            if let Some((e, _)) = tabs::current(&t) {
                e.view
                    .buffer()
                    .paste_clipboard(&e.view.clipboard(), None, e.view.is_editable());
            }
        }),
    );
    let (t, w2, st) = (tabs.clone(), w.clone(), set_status.clone());
    add(
        "find",
        &["<Ctrl>h"],
        Rc::new(move || search::open(&w2.clone().upcast(), t.clone(), st.clone())),
    );
    let (t, w2, st) = (tabs.clone(), w.clone(), set_status.clone());
    add(
        "find-only",
        &["<Ctrl>f"],
        Rc::new(move || finddlg::open(&w2.clone().upcast(), t.clone(), st.clone())),
    );
    let s = settings.clone();
    add("zoom-in", &["<Ctrl>plus"], Rc::new(move || zoom(&s, 0.1)));
    let s = settings.clone();
    add(
        "zoom-out",
        &["<Ctrl>minus"],
        Rc::new(move || zoom(&s, -0.1)),
    );
    let s = settings.clone();
    add(
        "zoom-reset",
        &["<Ctrl>0"],
        Rc::new(move || {
            install_font_css(&s.borrow().font, 1.0);
        }),
    );
    let (w2, s, t2, on_lang) = (w.clone(), settings.clone(), tabs.clone(), on_lang.clone());
    add(
        "settings",
        &[],
        Rc::new(move || {
            let apply = apply_settings_cb(&t2, &s);
            settingsdlg::open(w2.upcast_ref(), s.clone(), apply, on_lang.clone());
        }),
    );
    let w2 = w.clone();
    add(
        "about",
        &[],
        Rc::new(move || {
            let a = adw::AboutDialog::new();
            a.set_application_name("Ragnar Edit");
            a.set_version("0.1.0");
            a.set_developer_name("Jörg Schröder");
            a.set_license_type(gtk4::License::Gpl30);
            a.set_website("https://www.lieraos.com");
            a.set_comments(&gettext(
                "Native Wayland text editor for the Ragnar desktop",
            ));
            a.present(Some(w2.upcast_ref::<gtk4::Window>()));
        }),
    );
}

/// Applies theme/font/wrap live to every open tab — the callback the
/// settings dialog invokes after each change.
fn apply_settings_cb(tabs: &Rc<Tabs>, s: &Rc<RefCell<Settings>>) -> Rc<dyn Fn()> {
    let (t, st) = (tabs.clone(), s.clone());
    Rc::new(move || {
        let cfg = st.borrow();
        adw::StyleManager::default().set_color_scheme(if cfg.dark {
            adw::ColorScheme::ForceDark
        } else {
            adw::ColorScheme::ForceLight
        });
        crate::install_font_css(&cfg.font, 1.0);
        for (ed, _) in tabs::all(&t) {
            highlight::retint(&ed.view.buffer());
            ed.gutter.set_visible(cfg.line_numbers);
            ed.view.set_wrap_mode(if cfg.word_wrap {
                gtk4::WrapMode::Word
            } else {
                gtk4::WrapMode::None
            });
        }
    })
}

pub fn zoom(s: &Rc<RefCell<Settings>>, d: f64) {
    // Zoom is session-local: nudge the font size entry, don't persist.
    let font = s.borrow().font.clone();
    let (fam, sz) = font
        .rsplit_once(' ')
        .map(|(f, x)| (f.to_string(), x.parse::<f64>().unwrap_or(11.0)))
        .unwrap_or((font, 11.0));
    install_font_css(
        &format!("{} {}", fam, (sz * (1.0 + d)).clamp(6.0, 72.0)),
        1.0,
    );
}
