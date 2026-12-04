// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — the currency converter popover.
//
// A header button opens the converter: two dropdowns (from/to),
// an amount field, the result with the ECB rate and its date —
// the user always sees how fresh a rate is. The first ever use
// asks explicit consent for the network fetch, and only the
// "always" decision persists; everything else is honest either
// about using cached rates or about having none at all.

use crate::currency::{self, Consent, Rates};
use crate::i18n::tr;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// Shared converter state behind the popover widgets.
struct Conv {
    rates: Rc<RefCell<Option<Rates>>>,
    amount: gtk4::Entry,
    from: gtk4::DropDown,
    to: gtk4::DropDown,
    result: gtk4::Label,
    info: gtk4::Label,
}

/// Build the header button and everything behind it.
pub fn build_button(parent: &gtk4::ApplicationWindow) -> gtk4::MenuButton {
    let btn = gtk4::MenuButton::new();
    btn.set_label("€/$");
    btn.set_tooltip_text(Some(&tr("Währungen")));

    let amount = gtk4::Entry::new();
    amount.set_placeholder_text(Some(&tr("Betrag")));
    amount.set_width_chars(8);
    let from = gtk4::DropDown::from_strings(&["…"]);
    let to = gtk4::DropDown::from_strings(&["…"]);
    let result = gtk4::Label::new(None);
    result.add_css_class("calc-conv");
    let info = gtk4::Label::new(None);
    info.add_css_class("calc-conv");
    info.set_wrap(true);

    let conv_btn = gtk4::Button::with_label(&tr("Umrechnen"));
    conv_btn.add_css_class("suggested-action");

    let grid = gtk4::Grid::builder().row_spacing(6).column_spacing(6).build();
    grid.set_margin_top(10);
    grid.set_margin_bottom(10);
    grid.set_margin_start(10);
    grid.set_margin_end(10);
    grid.attach(&amount, 0, 0, 2, 1);
    grid.attach(&from, 0, 1, 1, 1);
    grid.attach(&to, 1, 1, 1, 1);
    grid.attach(&conv_btn, 0, 2, 2, 1);
    grid.attach(&result, 0, 3, 2, 1);
    grid.attach(&info, 0, 4, 2, 1);

    let pop = gtk4::Popover::new();
    pop.set_child(Some(&grid));
    btn.set_popover(Some(&pop));

    let st = Rc::new(Conv {
        rates: Rc::new(RefCell::new(currency::load_cache())),
        amount: amount.clone(),
        from: from.clone(),
        to: to.clone(),
        result,
        info,
    });

    // Conversion — pure once rates exist; errors are honest text.
    {
        let s = st.clone();
        let run = move || {
            let text = s.amount.text().to_string();
            let v = match text.trim().replace(',', ".").parse::<f64>() {
                Ok(v) => v,
                Err(_) => {
                    s.result.set_text(&tr("Fehler"));
                    return;
                }
            };
            let Some(rates) = s.rates.borrow().clone() else {
                s.result.set_text(&tr("Keine Kurse — offline"));
                return;
            };
            let codes = rates.codes();
            let f = codes.get(s.from.selected() as usize).cloned().unwrap_or_default();
            let t = codes.get(s.to.selected() as usize).cloned().unwrap_or_default();
            match rates.convert(v, &f, &t) {
                Ok(r) => {
                    s.result.set_text(&format!(
                        "{} {} = {} {}",
                        crate::actions::format_result(v),
                        f.to_uppercase(),
                        crate::actions::format_result(r),
                        t.to_uppercase()
                    ));
                }
                Err(_) => s.result.set_text(&tr("Fehler")),
            }
        };
        let r2 = run.clone();
        conv_btn.connect_clicked(move |_| run());
        amount.connect_activate(move |_| r2());
    }

    // Opening the popover: consent first, then rates.
    {
        let s = st.clone();
        let win = parent.clone();
        pop.connect_show(move |_| ensure_rates(&s, &win));
    }
    btn
}

/// The consent question — asked once, exactly as the user
/// demanded: always allow (persisted), only this time, or not at
/// all. The text says plainly what happens: one small file from
/// the ECB, once a day, nothing personal.
fn ask_consent(win: &gtk4::ApplicationWindow, cb: impl Fn(Consent) + 'static) {
    let d = gtk4::AlertDialog::builder().build();
    d.set_message(&tr("Internetzugriff für Währungskurse?"));
    d.set_detail(&tr(
        "Für aktuelle Kurse lädt der Rechner einmal täglich eine kleine Datei der Europäischen Zentralbank (EZB) herunter. Dabei werden keinerlei persönliche Daten übertragen. Kurse werden lokal zwischengespeichert und offline weitergenutzt.",
    ));
    d.set_buttons(&[
        &tr("Immer erlauben"),
        &tr("Nur diesmal"),
        &tr("Nicht erlauben"),
    ]);
    d.set_cancel_button(2);
    d.set_default_button(0);
    d.choose(Some(win), None::<&gtk4::gio::Cancellable>, move |res| {
        cb(match res {
            Ok(0) => Consent::Always,
            Ok(1) => Consent::ThisTime,
            _ => Consent::Never,
        });
    });
}

/// Consent check, then either use fresh cache or fetch. The fetch
/// runs on a worker thread — the GTK loop never blocks.
fn ensure_rates(st: &Rc<Conv>, win: &gtk4::ApplicationWindow) {
    if let Some(r) = st.rates.borrow().as_ref() {
        fill_dropdowns(st, &r.codes());
        let note = if currency::fresh_today(r) {
            format!("{} — {}", tr("Kurse der EZB vom"), r.date)
        } else {
            format!("{} — {}", tr("Kurse der EZB vom"), r.date)
                + &tr(" (zwischengespeichert, offline)")
        };
        st.info.set_text(&note);
        if currency::fresh_today(r) {
            return;
        }
    }
    match currency::load_consent() {
        Consent::Never => {
            st.info.set_text(&tr("Internetzugriff nicht erlaubt — keine Kurse"));
        }
        Consent::Always => start_fetch(st),
        _ => {
            let s = st.clone();
            let w = win.clone();
            ask_consent(&w.clone(), move |c| {
                currency::save_consent(c);
                match c {
                    Consent::Always | Consent::ThisTime => start_fetch(&s),
                    _ => s.info.set_text(&tr("Ohne Internet keine Kurse")),
                }
            });
        }
    }
}

/// Worker-thread fetch with the result handed back through a
/// polled slot — no crates beyond std and glib.
fn start_fetch(st: &Rc<Conv>) {
    st.info.set_text(&tr("Kurse werden geladen …"));
    let slot: Arc<Mutex<Option<Result<Rates, String>>>> = Arc::new(Mutex::new(None));
    {
        let slot = slot.clone();
        std::thread::spawn(move || {
            *slot.lock().unwrap() = Some(currency::fetch());
        });
    }
    let s = st.clone();
    glib_poll(slot, s, 0);
}

fn glib_poll(slot: Arc<Mutex<Option<Result<Rates, String>>>>, st: Rc<Conv>, n: u32) {
    gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
        let done = slot.lock().unwrap().take();
        match done {
            Some(Ok(rates)) => {
                fill_dropdowns(&st, &rates.codes());
                st.info.set_text(&format!("{} — {}", tr("Kurse der EZB vom"), rates.date));
                *st.rates.borrow_mut() = Some(rates);
            }
            Some(Err(_)) => {
                if st.rates.borrow().is_some() {
                    st.info.set_text(&tr("Aktualisierung fehlgeschlagen — alte Kurse"));
                } else {
                    st.info.set_text(&tr("Laden fehlgeschlagen — offline?"));
                }
            }
            None => {
                if n < 100 {
                    glib_poll(slot, st, n + 1);
                }
            }
        }
    });
}

/// Fill both dropdowns with the currency list once — refilling
/// mid-use would yank the user's selection.
fn fill_dropdowns(st: &Rc<Conv>, codes: &[String]) {
    let strings: Vec<&str> = codes.iter().map(|c| c.as_str()).collect();
    let sl = gtk4::StringList::new(&strings.iter().map(|s| s.to_uppercase()).collect::<Vec<_>>().iter().map(|x| x.as_str()).collect::<Vec<_>>());
    if st.from.model().map(|m| m.n_items()).unwrap_or(0) <= 1 {
        st.from.set_model(Some(&sl));
        st.from.set_selected(codes.iter().position(|c| c == "eur").unwrap_or(0) as u32);
        let sl2 = gtk4::StringList::new(&strings.iter().map(|s| s.to_uppercase()).collect::<Vec<_>>().iter().map(|x| x.as_str()).collect::<Vec<_>>());
        st.to.set_model(Some(&sl2));
        st.to.set_selected(codes.iter().position(|c| c == "usd").unwrap_or(0) as u32);
    }
}
