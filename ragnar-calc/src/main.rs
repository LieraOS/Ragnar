// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — Ragnar calculator, GTK4 shell.
//
// One expression entry, three modes from the header dropdown:
// Standard (the everyday pad), Erweitert (scientific block plus
// the DEG/RAD switch), Programmierer (hex letters, bitwise
// operators, a HEX/DEC/BIN base switch and a live conversion
// row). Memory keys, a history popover, clipboard copy and full
// keyboard control live here; the maths live in parser.rs.

mod actions;
mod curconv;
mod currency;
mod grids;
mod i18n;
mod parser;

use actions::Ctx;
use gtk4::prelude::*;
use i18n::tr;
use parser::{AngleMode, Base};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn main() {
    i18n::init();
    let app = gtk4::Application::new(
        Some("org.lieraos.ragnar.Calc"),
        gtk4::gio::ApplicationFlags::FLAGS_NONE,
    );
    app.connect_activate(build_ui);
    app.run_with_args(&[] as &[&str]);
}

fn build_ui(app: &gtk4::Application) {
    let window = gtk4::ApplicationWindow::new(app);
    window.set_title(Some(&tr("Rechner")));
    window.set_default_size(300, 420);

    let entry = gtk4::Entry::new();
    entry.add_css_class("calc-display");
    gtk4::prelude::EditableExt::set_alignment(&entry, 1.0);
    entry.set_placeholder_text(Some("0"));

    let conv = gtk4::Label::new(None);
    conv.add_css_class("calc-conv");
    conv.set_xalign(1.0);
    conv.set_visible(false);

    let ctx = Rc::new(Ctx {
        entry: entry.clone(),
        angle: Rc::new(Cell::new(AngleMode::Degrees)),
        base: Rc::new(Cell::new(Base::Dec)),
        mem: Rc::new(Cell::new(0.0)),
        has_mem: Rc::new(Cell::new(false)),
        just_evaled: Rc::new(Cell::new(false)),
        history: Rc::new(RefCell::new(actions::history_load())),
        conv: conv.clone(),
        refresh_history: Rc::new(RefCell::new(Box::new(|| {}) as Box<dyn Fn()>)),
    });

    let std_pad = grids::build_std(&ctx);
    let sci_pad = grids::build_sci(&ctx);
    let prog_pad = grids::build_prog(&ctx);
    sci_pad.grid.set_visible(false);
    prog_pad.grid.set_visible(false);

    let pads = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    pads.append(&sci_pad.grid);
    pads.append(&prog_pad.grid);
    pads.append(&std_pad.grid);

    // Base switch — three latched buttons, visible only in the
    // programmer mode. Switching re-reads the display in the old
    // base and prints it in the new one.
    let base_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    base_row.set_visible(false);
    let mut base_btns = Vec::new();
    for (label, b) in [("HEX", Base::Hex), ("DEC", Base::Dec), ("BIN", Base::Bin)] {
        let btn = gtk4::ToggleButton::with_label(label);
        btn.add_css_class("calc-fn");
        base_row.append(&btn);
        base_btns.push((btn, b));
    }
    base_btns[1].0.set_active(true);
    for (i, (btn, b)) in base_btns.iter().enumerate() {
        let others: Vec<gtk4::ToggleButton> = base_btns
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, (x, _))| x.clone())
            .collect();
        let c = ctx.clone();
        let bb = *b;
        btn.connect_toggled(move |selfbtn| {
            if !selfbtn.is_active() {
                return;
            }
            for o in &others {
                o.set_active(false);
            }
            // Reinterpret the current display in the new base.
            let t = c.entry.text();
            if let Ok(v) = parser::eval(t.as_str(), c.angle.get(), c.base.get()) {
                c.entry.set_text(&actions::format_base(v, bb));
                actions::update_conv(&c, v);
                c.entry.set_position(-1);
            }
            c.base.set(bb);
        });
    }

    // Dim the digit buttons the active base cannot represent —
    // in BIN only 0 and 1 stay alive, in DEC the hex letters die.
    let dim = {
        let stdb = std_pad.buttons.clone().into_iter().collect::<Vec<_>>();
        let progb = prog_pad.buttons.clone();
        move |base: Base, prog_visible: bool| {
            for (label, btn) in stdb.iter().chain(progb.iter()) {
                let ok = if !prog_visible {
                    true
                } else {
                    match label.as_str() {
                        "0" | "1" => true,
                        "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => base != Base::Bin,
                        "A" | "B" | "C" | "D" | "E" | "F" => base == Base::Hex,
                        _ => true,
                    }
                };
                btn.set_sensitive(ok);
            }
        }
    };
    let dimc = dim.clone();
    for (btn, _) in &base_btns {
        let c = ctx.clone();
        let d = dimc.clone();
        btn.connect_toggled(move |_| d(c.base.get(), true));
    }

    // Header: DEG/RAD left; history, copy and mode right.
    let header = gtk4::HeaderBar::new();
    let deg = gtk4::ToggleButton::with_label("DEG");
    deg.set_active(true);
    deg.set_visible(false);
    header.pack_start(&deg);
    let ca = ctx.angle.clone();
    deg.connect_toggled(move |b| {
        b.set_label(if b.is_active() { "DEG" } else { "RAD" });
        ca.set(if b.is_active() { AngleMode::Degrees } else { AngleMode::Radians });
    });

    // History popover — newest first, click reuses the result.
    let list = gtk4::ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::None);
    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_min_content_height(200);
    scroll.set_max_content_height(320);
    scroll.set_child(Some(&list));
    let pop = gtk4::Popover::new();
    pop.set_child(Some(&scroll));
    let hist_btn = gtk4::MenuButton::new();
    hist_btn.set_label("≡");
    hist_btn.set_tooltip_text(Some(&tr("Verlauf")));
    hist_btn.set_popover(Some(&pop));
    {
        let c = ctx.clone();
        let l = list.clone();
        let p = pop.clone();
        let e = entry.clone();
        *ctx.refresh_history.borrow_mut() = Box::new(move || {
            while let Some(child) = l.first_child() {
                l.remove(&child);
            }
            for (expr, result) in c.history.borrow().iter() {
                let row_label = gtk4::Label::new(Some(&format!("{expr} = {result}")));
                row_label.set_xalign(0.0);
                row_label.set_margin_start(8);
                row_label.set_margin_end(8);
                row_label.set_margin_top(4);
                row_label.set_margin_bottom(4);
                l.append(&row_label);
            }
            let _ = (p.clone(), e.clone());
        });
    }
    {
        let e = entry.clone();
        let c = ctx.clone();
        let p = pop.clone();
        list.connect_row_activated(move |_, row| {
            if let Some((_, result)) = c.history.borrow().get(row.index() as usize) {
                e.set_text(result);
                e.set_position(-1);
                p.popdown();
            }
        });
    }
    header.pack_end(&hist_btn);

    // Copy button — the display text into the clipboard.
    let copy_btn = gtk4::Button::with_label("⧉");
    copy_btn.set_tooltip_text(Some(&tr("Kopieren")));
    {
        let e = entry.clone();
        copy_btn.connect_clicked(move |_| {
            if let Some(d) = gtk4::gdk::Display::default() {
                d.clipboard().set_text(&e.text());
            }
        });
    }
    header.pack_end(&copy_btn);
    header.pack_end(&curconv::build_button(&window));

    // Mode dropdown — decides which pads and helpers are visible.
    let modes = gtk4::DropDown::from_strings(&[
        &tr("Standard"),
        &tr("Erweitert"),
        &tr("Programmierer"),
    ]);
    {
        let sci_g = sci_pad.grid.clone();
        let prog_g = prog_pad.grid.clone();
        let dg = deg.clone();
        let cv = conv.clone();
        let br = base_row.clone();
        let win = window.clone();
        let d = dim.clone();
        let c = ctx.clone();
        modes.connect_selected_notify(move |dd| {
            let mode = dd.selected();
            sci_g.set_visible(mode == 1);
            prog_g.set_visible(mode == 2);
            dg.set_visible(mode == 1);
            cv.set_visible(mode == 2);
            br.set_visible(mode == 2);
            if mode != 2 {
                c.base.set(Base::Dec);
            }
            d(c.base.get(), mode == 2);
            win.set_default_size(match mode {
                1 => 570,
                2 => 570,
                _ => 300,
            }, 420);
        });
    }
    header.pack_end(&modes);
    window.set_titlebar(Some(&header));

    // Keyboard control — Escape clears, Ctrl+C copies, a digit
    // right after "=" starts a fresh calculation even when typed.
    let keyc = gtk4::EventControllerKey::new();
    {
        let c = ctx.clone();
        keyc.connect_key_pressed(move |_, key, _, state| {
            if key == gtk4::gdk::Key::Escape {
                actions::clear_all(&c);
                return gtk4::glib::Propagation::Stop;
            }
            if state.contains(gtk4::gdk::ModifierType::CONTROL_MASK)
                && key == gtk4::gdk::Key::c
            {
                if let Some(d) = gtk4::gdk::Display::default() {
                    d.clipboard().set_text(&c.entry.text());
                }
                return gtk4::glib::Propagation::Stop;
            }
            if c.just_evaled.get() {
                if let Some(ch) = key.to_unicode() {
                    if ch.is_ascii_digit() || ch == '.' || ch == ',' {
                        c.entry.set_text("");
                        c.just_evaled.set(false);
                    } else if "+-*/%^".contains(ch) {
                        c.just_evaled.set(false);
                    }
                }
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    window.add_controller(keyc);

    // Enter in the entry evaluates — the accelerator that the old
    // TODO still listed as open even though it long worked.
    {
        let c = ctx.clone();
        entry.connect_activate(move |_| actions::evaluate(&c));
    }

    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    root.set_margin_top(6);
    root.set_margin_bottom(6);
    root.set_margin_start(6);
    root.set_margin_end(6);
    root.append(&entry);
    root.append(&conv);
    root.append(&base_row);
    root.append(&pads);
    window.set_child(Some(&root));

    load_css();
    window.present();
}

/// Display font, key sizing, conversion-row styling.
fn load_css() {
    let css = gtk4::CssProvider::new();
    css.load_from_data(
        "entry.calc-display { font-size: 24px; font-family: monospace; }\
         button.calc-key { min-width: 52px; min-height: 42px; }\
         button.calc-fn { font-size: 13px; min-height: 30px; }\
         label.calc-conv { font-family: monospace; font-size: 11px; opacity: 0.75; }",
    );
    if let Some(d) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &d,
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
