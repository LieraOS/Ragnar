//! Ragnar Edit — GPL-3.0-or-later, Copyright (C) 2026 Jörg Schröder
//!
//! Find & Replace dialog: case sensitivity, whole-word toggle and an
//! option to search across all open tabs (the original's multi-tab
//! search). Highlighting uses a dedicated TextTag on every match.

use gtk4::prelude::*;
use std::rc::Rc;

use crate::editor;
use crate::tabs::{self, Tabs};

const TAG: &str = "findhit";

fn find_tag(buf: &gtk4::TextBuffer) -> gtk4::TextTag {
    if let Some(t) = buf.tag_table().lookup(TAG) {
        return t;
    }
    let t = gtk4::TextTag::new(Some(TAG));
    t.set_property("background", "#ffe58f");
    t.set_property("foreground", "#1a1a1a");
    buf.tag_table().add(&t);
    t
}

/// Removes stale hit highlighting from a buffer.
pub fn clear(buf: &gtk4::TextBuffer) {
    if let Some(t) = buf.tag_table().lookup(TAG) {
        let (s, e) = buf.bounds();
        buf.remove_tag(&t, &s, &e);
    }
}

/// Tags every match in `buf`, returns the count. Positions come
/// from the unicode-safe core: what gets tagged is exactly what
/// replacement will touch — byte tricks belong to the past.
pub fn tag_all(buf: &gtk4::TextBuffer, needle: &str, case: bool, word: bool) -> usize {
    clear(buf);
    if needle.is_empty() {
        return 0;
    }
    let tag = find_tag(buf);
    let (s, e) = buf.bounds();
    let hay = buf.text(&s, &e, true).to_string();
    let hits = crate::searchcore::find_all(&hay, needle, case, word);
    for (i, h) in hits.iter().enumerate() {
        let i1 = buf.iter_at_offset(h.start as i32);
        let i2 = buf.iter_at_offset(h.end as i32);
        buf.apply_tag(&tag, &i1, &i2);
        if i == 0 {
            buf.select_range(&i1, &i2);
        }
    }
    hits.len()
}

/// Opens the Find & Replace dialog bound to `tabs`.
pub fn open(parent: &gtk4::Window, tabs: Rc<Tabs>, set_status: Rc<dyn Fn(String)>) {
    let dlg = gtk4::Window::new();
    dlg.set_title(Some(&gettextrs::gettext("Find and Replace")));
    dlg.set_transient_for(Some(parent));
    dlg.set_modal(true);
    dlg.set_default_size(420, -1);

    let find = gtk4::Entry::new();
    find.set_placeholder_text(Some(&gettextrs::gettext("Find")));
    let repl = gtk4::Entry::new();
    repl.set_placeholder_text(Some(&gettextrs::gettext("Replace with")));
    let case_cb = gtk4::CheckButton::with_label(&gettextrs::gettext("Match case"));
    let word_cb = gtk4::CheckButton::with_label(&gettextrs::gettext("Whole word"));
    let all_cb = gtk4::CheckButton::with_label(&gettextrs::gettext("Search all tabs"));
    let status = gtk4::Label::new(None);
    status.set_halign(gtk4::Align::Start);

    let grid = gtk4::Grid::new();
    grid.set_margin_top(12);
    grid.set_margin_bottom(12);
    grid.set_margin_start(12);
    grid.set_margin_end(12);
    grid.set_row_spacing(8);
    grid.set_column_spacing(8);
    grid.attach(
        &gtk4::Label::new(Some(&gettextrs::gettext("Find:"))),
        0,
        0,
        1,
        1,
    );
    grid.attach(&find, 1, 0, 3, 1);
    grid.attach(
        &gtk4::Label::new(Some(&gettextrs::gettext("Replace:"))),
        0,
        1,
        1,
        1,
    );
    grid.attach(&repl, 1, 1, 3, 1);
    grid.attach(&case_cb, 1, 2, 1, 1);
    grid.attach(&word_cb, 2, 2, 1, 1);
    grid.attach(&all_cb, 3, 2, 1, 1);

    let b_find = gtk4::Button::with_label(&gettextrs::gettext("Find next"));
    let b_repl = gtk4::Button::with_label(&gettextrs::gettext("Replace"));
    let b_all = gtk4::Button::with_label(&gettextrs::gettext("Replace all"));
    let b_close = gtk4::Button::with_label(&gettextrs::gettext("Close"));
    let btns = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btns.set_halign(gtk4::Align::End);
    for b in [&b_find, &b_repl, &b_all, &b_close] {
        btns.append(b);
    }
    grid.attach(&btns, 0, 3, 4, 1);
    grid.attach(&status, 0, 4, 4, 1);
    dlg.set_child(Some(&grid));

    let run_find = {
        let (dlg, status, set_status, tabs) = (
            dlg.clone(),
            status.clone(),
            set_status.clone(),
            tabs.clone(),
        );
        move |find: &gtk4::Entry,
              case: &gtk4::CheckButton,
              word: &gtk4::CheckButton,
              all: &gtk4::CheckButton| {
            let needle = find.text().to_string();
            if needle.is_empty() {
                return;
            }
            let mut hits = 0usize;
            if all.is_active() {
                for (ed, page) in tabs::all(&tabs) {
                    let n = tag_all(
                        &ed.view.buffer(),
                        &needle,
                        case.is_active(),
                        word.is_active(),
                    );
                    tabs::set_hit_indicator(&page, n > 0);
                    hits += n;
                }
            } else if let Some((ed, page)) = tabs::current(&tabs) {
                hits += tag_all(
                    &ed.view.buffer(),
                    &needle,
                    case.is_active(),
                    word.is_active(),
                );
                for (_, p) in tabs::all(&tabs) {
                    tabs::set_hit_indicator(&p, p == page);
                }
            }
            let msg = format!("{} {}", hits, gettextrs::gettext("matches"));
            status.set_text(&msg);
            set_status(msg);
            let _ = dlg;
        }
    };

    {
        let (f, c, wd, a) = (
            find.clone(),
            case_cb.clone(),
            word_cb.clone(),
            all_cb.clone(),
        );
        b_find.connect_clicked(move |_| run_find(&f, &c, &wd, &a));
    }
    {
        let (tabs, status, repl) = (tabs.clone(), status.clone(), repl.clone());
        b_repl.connect_clicked(move |_| {
            if let Some((ed, _)) = tabs::current(&tabs) {
                let buf = ed.view.buffer();
                if let Some((mut a, mut b)) = buf.selection_bounds() {
                    buf.delete(&mut a, &mut b);
                    let mut it = buf.iter_at_mark(&buf.get_insert());
                    buf.insert(&mut it, &repl.text());
                }
                let _ = &status;
            }
        });
    }
    {
        let (tabs, status, find, repl, case_cb, word_cb) = (
            tabs.clone(),
            status.clone(),
            find.clone(),
            repl.clone(),
            case_cb.clone(),
            word_cb.clone(),
        );
        b_all.connect_clicked(move |_| {
            let needle = find.text().to_string();
            let rep = repl.text().to_string();
            let mut total = 0usize;
            for (ed, _) in tabs::all(&tabs) {
                let buf = ed.view.buffer();
                let (s, e) = buf.bounds();
                let hay = buf.text(&s, &e, true).to_string();
                if needle.is_empty() {
                    continue;
                }
                let (newt, n) = crate::searchcore::replace_all(
                    &hay,
                    &needle,
                    &rep,
                    case_cb.is_active(),
                    word_cb.is_active(),
                );
                if n > 0 {
                    total += n;
                    editor::set_text(&ed, &newt);
                    *ed.dirty.borrow_mut() = true;
                }
            }
            status.set_text(&format!("{} {}", total, gettextrs::gettext("replacements")));
        });
    }
    {
        let tabs2 = tabs.clone();
        b_close.connect_clicked(move |b| {
            for (_, p) in tabs::all(&tabs2) {
                tabs::set_hit_indicator(&p, false);
            }
            b.root().and_downcast::<gtk4::Window>().unwrap().close();
        });
    }
    dlg.present();
}
