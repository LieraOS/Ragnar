// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — keypad construction.
//
// Three blocks: the always-visible standard pad, the scientific
// pad revealed in "Erweitert", and the programmer pad revealed in
// "Programmierer". Every button reports its label back so the
// base switch can dim digits the current base cannot represent.

use crate::actions::{self, Ctx};
use gtk4::prelude::*;
use std::rc::Rc;

/// What a button does when clicked.
pub enum Key {
    Insert(&'static str),
    Func(&'static str),
    ClearToken,
    Clear,
    Back,
    Negate,
    Eval,
    MemClear,
    MemRecall,
    MemPlus,
    MemMinus,
}

/// One built keypad: the grid plus every button with its label.
pub struct Pad {
    pub grid: gtk4::Grid,
    pub buttons: Vec<(String, gtk4::Button)>,
}

fn add(pad: &mut Pad, ctx: &Rc<Ctx>, col: i32, row: i32, label: &str, key: Key, small: bool) {
    let b = gtk4::Button::with_label(label);
    b.add_css_class("calc-key");
    if small {
        b.add_css_class("calc-fn");
    }
    if label == "=" {
        b.add_css_class("suggested-action");
    }
    let c = ctx.clone();
    match key {
        Key::Insert(t) => {
            b.connect_clicked(move |_| actions::insert(&c, t));
        }
        Key::Func(n) => {
            b.connect_clicked(move |_| actions::func_wrap(&c, n));
        }
        Key::ClearToken => {
            b.connect_clicked(move |_| actions::clear_token(&c));
        }
        Key::Clear => {
            b.connect_clicked(move |_| actions::clear_all(&c));
        }
        Key::Back => {
            b.connect_clicked(move |_| actions::backspace(&c));
        }
        Key::Negate => {
            b.connect_clicked(move |_| actions::negate(&c));
        }
        Key::Eval => {
            b.connect_clicked(move |_| actions::evaluate(&c));
        }
        Key::MemClear => {
            b.connect_clicked(move |_| actions::mem_clear(&c));
        }
        Key::MemRecall => {
            b.connect_clicked(move |_| actions::mem_recall(&c));
        }
        Key::MemPlus => {
            b.connect_clicked(move |_| actions::mem_add(&c, 1.0));
        }
        Key::MemMinus => {
            b.connect_clicked(move |_| actions::mem_add(&c, -1.0));
        }
    }
    // Focus returns to the entry after every click so typed input
    // never dies on a focused button.
    let e = ctx.entry.clone();
    b.connect_clicked(move |_| {
        e.grab_focus();
        e.set_position(-1);
    });
    pad.grid.attach(&b, col, row, 1, 1);
    pad.buttons.push((label.to_string(), b));
}

fn new_grid() -> gtk4::Grid {
    gtk4::Grid::builder().row_spacing(4).column_spacing(4).build()
}

/// The always-visible standard keypad (4 columns) with the
/// memory row on top — MC MR M+ M− like every real machine.
pub fn build_std(ctx: &Rc<Ctx>) -> Pad {
    let mut pad = Pad { grid: new_grid(), buttons: Vec::new() };
    let rows: [[(&str, Key); 4]; 7] = [
        [("MC", Key::MemClear), ("MR", Key::MemRecall), ("M+", Key::MemPlus), ("M−", Key::MemMinus)],
        [("%", Key::Insert("%")), ("CE", Key::ClearToken), ("C", Key::Clear), ("⌫", Key::Back)],
        [("1/x", Key::Func("1/")), ("x²", Key::Insert("^2")), ("√", Key::Func("sqrt")), ("÷", Key::Insert("÷"))],
        [("7", Key::Insert("7")), ("8", Key::Insert("8")), ("9", Key::Insert("9")), ("×", Key::Insert("×"))],
        [("4", Key::Insert("4")), ("5", Key::Insert("5")), ("6", Key::Insert("6")), ("−", Key::Insert("−"))],
        [("1", Key::Insert("1")), ("2", Key::Insert("2")), ("3", Key::Insert("3")), ("+", Key::Insert("+"))],
        [("±", Key::Negate), ("0", Key::Insert("0")), (".", Key::Insert(".")), ("=", Key::Eval)],
    ];
    for (row, cols) in rows.into_iter().enumerate() {
        for (col, (label, key)) in cols.into_iter().enumerate() {
            let small = row == 0 || label.len() > 1;
            add(&mut pad, ctx, col as i32, row as i32, label, key, small);
        }
    }
    pad
}

/// The scientific block (3 columns) for "Erweitert".
pub fn build_sci(ctx: &Rc<Ctx>) -> Pad {
    let mut pad = Pad { grid: new_grid(), buttons: Vec::new() };
    let cells: [(&str, Key); 18] = [
        ("(", Key::Insert("(")), (")", Key::Insert(")")), ("|x|", Key::Func("abs")),
        ("sin", Key::Func("sin")), ("cos", Key::Func("cos")), ("tan", Key::Func("tan")),
        ("asin", Key::Func("asin")), ("acos", Key::Func("acos")), ("atan", Key::Func("atan")),
        ("ln", Key::Func("ln")), ("log", Key::Func("log")), ("eˣ", Key::Func("exp")),
        ("xʸ", Key::Insert("^")), ("10ˣ", Key::Func("10^")), ("n!", Key::Insert("!")),
        ("π", Key::Insert("π")), ("e", Key::Insert("e")), ("mod", Key::Insert(" mod ")),
    ];
    for (i, (label, key)) in cells.into_iter().enumerate() {
        add(&mut pad, ctx, i as i32 % 3, i as i32 / 3, label, key, true);
    }
    pad
}

/// The programmer block (3 columns): hex digits plus the bitwise
/// operators — shown in "Programmierer" next to the standard pad.
pub fn build_prog(ctx: &Rc<Ctx>) -> Pad {
    let mut pad = Pad { grid: new_grid(), buttons: Vec::new() };
    let cells: [(&str, Key); 18] = [
        ("A", Key::Insert("A")), ("B", Key::Insert("B")), ("C", Key::Insert("C")),
        ("D", Key::Insert("D")), ("E", Key::Insert("E")), ("F", Key::Insert("F")),
        ("and", Key::Insert(" and ")), ("or", Key::Insert(" or ")), ("xor", Key::Insert(" xor ")),
        ("not", Key::Insert("not ")), ("shl", Key::Insert(" shl ")), ("shr", Key::Insert(" shr ")),
        ("<<", Key::Insert("<<")), (">>", Key::Insert(">>")), ("(", Key::Insert("(")),
        (")", Key::Insert(")")), ("0x", Key::Insert("0x")), ("0b", Key::Insert("0b")),
    ];
    for (i, (label, key)) in cells.into_iter().enumerate() {
        add(&mut pad, ctx, i as i32 % 3, i as i32 / 3, label, key, true);
    }
    pad
}
