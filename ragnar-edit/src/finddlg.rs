//! Ragnar Edit — GPL-3.0-or-later, Copyright (C) 2026 Jörg Schröder
//!
//! The standalone Find dialog — separate from Find & Replace,
//! because looking for something is not changing something.
//! Incremental: every keystroke re-tags and jumps to the first
//! hit; Enter/Shift-Enter steps forward/backward through matches.
//! "All tabs" tags every open document at once.

use gtk4::prelude::*;
use std::rc::Rc;

use crate::search::{clear, tag_all};
use crate::searchcore::find_all;
use crate::tabs::{self, Tabs};
use gettextrs::gettext;

/// Jump the view to hit number `idx` of the current needle in the
/// current tab, wrapping around — the Find-next machinery shared
/// by buttons and Enter keys.
fn step(tabs: &Rc<Tabs>, needle: &str, case: bool, word: bool, forward: bool) {
    let Some((ed, _)) = tabs::current(tabs) else {
        return;
    };
    let buf = ed.view.buffer();
    let (s, e) = buf.bounds();
    let hay = buf.text(&s, &e, true).to_string();
    let hits = find_all(&hay, needle, case, word);
    if hits.is_empty() {
        return;
    }
    // Where is the cursor now — pick the next hit past it (or the
    // previous before it), wrapping at the edges.
    let cur = buf.iter_at_mark(&buf.get_insert()).offset() as usize;
    let pick = if forward {
        hits.iter()
            .find(|h| h.start >= cur)
            .or_else(|| hits.first())
    } else {
        hits.iter()
            .rev()
            .find(|h| (h.end as usize) < cur)
            .or_else(|| hits.last())
    };
    if let Some(h) = pick {
        let i1 = buf.iter_at_offset(h.start as i32);
        let i2 = buf.iter_at_offset(h.end as i32);
        buf.select_range(&i1, &i2);
        ed.view.scroll_to_iter(&mut i1.clone(), 0.1, false, 0.5, 0.5);
    }
}

/// Open the Find dialog.
pub fn open(parent: &gtk4::Window, tabs: Rc<Tabs>, set_status: Rc<dyn Fn(String)>) {
    let dlg = gtk4::Window::new();
    dlg.set_title(Some(&gettext("Find")));
    dlg.set_transient_for(Some(parent));
    dlg.set_modal(false);
    dlg.set_default_size(380, -1);

    let find = gtk4::Entry::new();
    find.set_placeholder_text(Some(&gettext("Find")));
    find.set_hexpand(true);
    let case_cb = gtk4::CheckButton::with_label(&gettext("Match case"));
    let word_cb = gtk4::CheckButton::with_label(&gettext("Whole word"));
    let all_cb = gtk4::CheckButton::with_label(&gettext("Search all tabs"));
    let status = gtk4::Label::new(None);
    status.set_halign(gtk4::Align::Start);
    let b_next = gtk4::Button::with_label(&gettext("Next"));
    let b_prev = gtk4::Button::with_label(&gettext("Previous"));
    let b_close = gtk4::Button::with_label(&gettext("Close"));

    let grid = gtk4::Grid::new();
    grid.set_margin_top(12);
    grid.set_margin_bottom(12);
    grid.set_margin_start(12);
    grid.set_margin_end(12);
    grid.set_row_spacing(8);
    grid.set_column_spacing(8);
    grid.attach(&find, 0, 0, 3, 1);
    grid.attach(&case_cb, 0, 1, 1, 1);
    grid.attach(&word_cb, 1, 1, 1, 1);
    grid.attach(&all_cb, 2, 1, 1, 1);
    grid.attach(&b_prev, 0, 2, 1, 1);
    grid.attach(&b_next, 1, 2, 1, 1);
    grid.attach(&b_close, 2, 2, 1, 1);
    grid.attach(&status, 0, 3, 3, 1);
    dlg.set_child(Some(&grid));

    // Retag everything the options cover and report the count —
    // the incremental heart, fired on every keystroke and toggle.
    let refresh = {
        let tabs = tabs.clone();
        let find = find.clone();
        let case_cb = case_cb.clone();
        let word_cb = word_cb.clone();
        let all_cb = all_cb.clone();
        let status = status.clone();
        let set_status = set_status.clone();
        move || {
            let needle = find.text().to_string();
            let mut hits = 0usize;
            if all_cb.is_active() {
                for (ed, page) in tabs::all(&tabs) {
                    let n = tag_all(&ed.view.buffer(), &needle, case_cb.is_active(), word_cb.is_active());
                    tabs::set_hit_indicator(&page, n > 0);
                    hits += n;
                }
            } else if let Some((ed, page)) = tabs::current(&tabs) {
                hits = tag_all(&ed.view.buffer(), &needle, case_cb.is_active(), word_cb.is_active());
                for (_, p) in tabs::all(&tabs) {
                    tabs::set_hit_indicator(&p, p == page && hits > 0);
                }
            }
            let msg = format!("{} {}", hits, gettext("matches"));
            status.set_text(&msg);
            set_status(msg);
            // Jump straight to the first hit while typing — that
            // is what makes it incremental instead of a form.
            if !needle.is_empty() {
                step(&tabs, &needle, case_cb.is_active(), word_cb.is_active(), true);
            }
        }
    };

    {
        let r = refresh.clone();
        find.connect_changed(move |_| r());
    }
    for cb in [&case_cb, &word_cb, &all_cb] {
        let r = refresh.clone();
        cb.connect_toggled(move |_| r());
    }
    // Enter steps forward, Shift+Enter backward — editor habit.
    {
        let tabs = tabs.clone();
        let find2 = find.clone();
        let (c, w) = (case_cb.clone(), word_cb.clone());
        let keys = gtk4::EventControllerKey::new();
        let dlg2 = dlg.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            if key == gtk4::gdk::Key::Return || key == gtk4::gdk::Key::KP_Enter {
                step(
                    &tabs,
                    &find2.text(),
                    c.is_active(),
                    w.is_active(),
                    !state.contains(gtk4::gdk::ModifierType::SHIFT_MASK),
                );
                return gtk4::glib::Propagation::Stop;
            }
            if key == gtk4::gdk::Key::Escape {
                dlg2.close();
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
        dlg.add_controller(keys);
    }
    {
        let tabs = tabs.clone();
        let find = find.clone();
        let (c, w) = (case_cb.clone(), word_cb.clone());
        b_next.connect_clicked(move |_| step(&tabs, &find.text(), c.is_active(), w.is_active(), true));
    }
    {
        let tabs = tabs.clone();
        let find = find.clone();
        let (c, w) = (case_cb.clone(), word_cb.clone());
        b_prev.connect_clicked(move |_| step(&tabs, &find.text(), c.is_active(), w.is_active(), false));
    }
    b_close.connect_clicked(move |b| {
        if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
            w.close();
        }
    });
    // Closing clears the hit tags so no stale yellow survives.
    {
        let tabs = tabs.clone();
        dlg.connect_close_request(move |_| {
            for (ed, page) in tabs::all(&tabs) {
                clear(&ed.view.buffer());
                tabs::set_hit_indicator(&page, false);
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    dlg.present();
    find.grab_focus();
}
