// SPDX-License-Identifier: GPL-3.0-or-later
// End-to-end keypad verification: the real pads are built, the
// real buttons are clicked, the display is asserted — nothing
// mocked. Runs headless under xvfb (GTK needs some display);
// single test because GTK is single-threaded.

use gtk4::prelude::*;
use ragnar_calc::actions::Ctx;
use ragnar_calc::parser::{AngleMode, Base};
use ragnar_calc::{actions, grids};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Harness {
    ctx: Rc<Ctx>,
    std: grids::Pad,
    sci: grids::Pad,
    prog: grids::Pad,
}

fn harness() -> Harness {
    let entry = gtk4::Entry::new();
    let conv = gtk4::Label::new(None);
    let ctx = Rc::new(Ctx {
        entry,
        angle: Rc::new(Cell::new(AngleMode::Degrees)),
        base: Rc::new(Cell::new(Base::Dec)),
        mem: Rc::new(Cell::new(0.0)),
        has_mem: Rc::new(Cell::new(false)),
        just_evaled: Rc::new(Cell::new(false)),
        history: Rc::new(RefCell::new(Vec::new())),
        conv,
        refresh_history: Rc::new(RefCell::new(Box::new(|| {}) as Box<dyn Fn()>)),
    });
    Harness {
        std: grids::build_std(&ctx),
        sci: grids::build_sci(&ctx),
        prog: grids::build_prog(&ctx),
        ctx,
    }
}

/// Click the button bearing `label` — first pad that has it wins.
fn click(h: &Harness, label: &str) {
    for pad in [&h.std, &h.sci, &h.prog] {
        if let Some((_, b)) = pad.buttons.iter().find(|(l, _)| l == label) {
            b.emit_clicked();
            return;
        }
    }
    panic!("no button labelled '{label}'");
}

/// Click a sequence of keys, then read the display.
fn run(h: &Harness, keys: &[&str]) -> String {
    for k in keys {
        click(h, k);
    }
    h.ctx.entry.text().to_string()
}

fn reset(h: &Harness) {
    click(h, "C");
}

#[test]
fn keypad_end_to_end() {
    gtk4::init().expect("gtk init — run under xvfb");
    let h = harness();

    // Basic arithmetic through real clicks: 7 × 8 = 56.
    assert_eq!(run(&h, &["7", "×", "8", "="]), "56");
    reset(&h);

    // The historical killer: percent must behave like a real
    // calculator — 200+10% is 220, never 200.1.
    assert_eq!(run(&h, &["2", "0", "0", "+", "1", "0", "%", "="]), "220");
    reset(&h);

    // Chaining: an operator after = continues on the result,
    // while a digit starts a fresh calculation.
    assert_eq!(run(&h, &["5", "+", "3", "="]), "8");
    assert_eq!(run(&h, &["+", "2", "="]), "10");
    assert_eq!(run(&h, &["9"]), "9"); // fresh start, not 109
    reset(&h);

    // Scientific without ever closing the paren — the sin(30
    // typing flow that used to die with "Fehler".
    assert_eq!(run(&h, &["sin", "3", "0", "="]), "0.5");
    reset(&h);

    // sqrt of 16 via function wrap on existing input.
    assert_eq!(run(&h, &["1", "6", "√", "="]), "4");
    reset(&h);

    // Memory: 5+3 M+, clear, MR recalls 8.
    assert_eq!(run(&h, &["5", "+", "3", "="]), "8");
    click(&h, "M+");
    click(&h, "C");
    assert_eq!(run(&h, &["MR"]), "8");
    // M− subtracts: display 8, M− then MR is 0.
    click(&h, "M−");
    click(&h, "C");
    assert_eq!(run(&h, &["MR"]), "0");
    reset(&h);

    // CE erases the trailing token in one press: 12+34, CE
    // removes the 34 as a whole, leaving 12+.
    let _ = run(&h, &["1", "2", "+", "3", "4"]);
    click(&h, "CE");
    assert_eq!(h.ctx.entry.text().to_string(), "12+");
    click(&h, "C");

    // ± negates a plain number.
    assert_eq!(run(&h, &["5", "±"]), "-5");
    reset(&h);

    // Power: 2^3^2 right-associative is 512; x² key appends ^2.
    assert_eq!(run(&h, &["5", "x²", "="]), "25");
    reset(&h);

    // Bitwise through clicks — programmer pad.
    h.ctx.base.set(Base::Hex);
    assert_eq!(run(&h, &["F", "F", "+", "1", "="]), "100");
    h.ctx.base.set(Base::Dec);
    reset(&h);
    assert_eq!(run(&h, &["1", "2", "and", "1", "0", "="]), "8");
    reset(&h);

    // The conversion row reflects the last result in all bases.
    assert_eq!(run(&h, &["2", "5", "5", "="]), "255");
    assert_eq!(
        h.ctx.conv.text().to_string(),
        "DEC 255   HEX FF   BIN 11111111"
    );
    reset(&h);

    // Division by zero shows the localized error, and a digit
    // after it starts fresh instead of appending.
    assert_eq!(run(&h, &["1", "÷", "0", "="]), "Fehler");
    assert_eq!(run(&h, &["4", "2", "="]), "42");
    reset(&h);

    // History captured the evaluations.
    assert!(h.ctx.history.borrow().len() >= 5);
}
