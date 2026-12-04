// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — keypad actions and shared state.
//
// Every button and key funnels into one of these functions; the
// state they share lives in Ctx. Calculator conventions are kept
// here with care: a digit typed right after "=" starts a NEW
// calculation while an operator continues on the result; the
// display base of programmer mode decides how results print.

use gtk4::prelude::*;
use crate::i18n::tr;
use crate::parser::{self, AngleMode, Base};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Everything a key press may need, shared via Rc.
pub struct Ctx {
    pub entry: gtk4::Entry,
    pub angle: Rc<Cell<AngleMode>>,
    pub base: Rc<Cell<Base>>,
    pub mem: Rc<Cell<f64>>,
    pub has_mem: Rc<Cell<bool>>,
    pub just_evaled: Rc<Cell<bool>>,
    pub history: Rc<RefCell<Vec<(String, String)>>>,
    pub conv: gtk4::Label,
    /// Rebuilds the history popover rows when it changes.
    pub refresh_history: Rc<RefCell<Box<dyn Fn()>>>,
}

/// Integers print plainly; fractions keep up to 10 decimals with
/// trailing zeros trimmed.
pub fn format_result(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{v:.0}");
    }
    format!("{v:.10}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

/// Integer value in the display base — sign-magnitude, upper-case
/// hex digits, no prefix clutter inside the entry itself.
pub fn format_base(v: f64, base: Base) -> String {
    if v.fract() != 0.0 || v.abs() > 9.0e15 {
        return format_result(v);
    }
    let i = v as i64;
    let mag = i.unsigned_abs();
    let s = match base {
        Base::Dec => format!("{mag}"),
        Base::Hex => format!("{mag:X}"),
        Base::Bin => format!("{mag:b}"),
    };
    if i < 0 {
        format!("-{s}")
    } else {
        s
    }
}

/// Append text at the end of the entry. Right after an evaluation
/// a fresh digit or separator starts a new calculation; operators
/// continue on the result — the behaviour every real calculator
/// and therefore every user expects.
pub fn insert(ctx: &Rc<Ctx>, text: &str) {
    let starts_new = matches!(text, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "." | "A" | "B" | "C" | "D" | "E" | "F");
    if ctx.just_evaled.get() && starts_new {
        ctx.entry.set_text("");
    }
    ctx.just_evaled.set(false);
    let mut pos = ctx.entry.position();
    if pos < 0 {
        pos = ctx.entry.text().len() as i32;
    }
    ctx.entry.insert_text(text, &mut pos);
    ctx.entry.set_position(-1);
}

/// Wrap the whole entry in `name(...)`, or insert `name(` when
/// empty. The parser forgives the never-typed closing paren.
pub fn func_wrap(ctx: &Rc<Ctx>, name: &str) {
    ctx.just_evaled.set(false);
    let t = ctx.entry.text();
    ctx.entry.set_text(&if t.is_empty() {
        format!("{name}(")
    } else {
        format!("{name}({t})")
    });
    ctx.entry.set_position(-1);
}

/// Evaluate the entry, write the result back in the display base,
/// feed the history and the programmer conversion row.
pub fn evaluate(ctx: &Rc<Ctx>) {
    let text = ctx.entry.text();
    if text.trim().is_empty() {
        return;
    }
    match parser::eval(text.as_str(), ctx.angle.get(), ctx.base.get()) {
        Ok(v) => {
            let out = format_base(v, ctx.base.get());
            ctx.history
                .borrow_mut()
                .insert(0, (text.to_string(), out.clone()));
            ctx.history.borrow_mut().truncate(50);
            (ctx.refresh_history.borrow())();
            history_save(ctx);
            ctx.entry.set_text(&out);
            update_conv(ctx, v);
            ctx.just_evaled.set(true);
        }
        Err(_) => {
            ctx.entry.set_text(&tr("Fehler"));
            ctx.just_evaled.set(true);
        }
    }
    ctx.entry.set_position(-1);
}

/// The conversion row under the display — programmer mode shows
/// the last result in all three bases at once.
pub fn update_conv(ctx: &Rc<Ctx>, v: f64) {
    if v.fract() != 0.0 || v.abs() > 9.0e15 {
        ctx.conv.set_text("");
        return;
    }
    ctx.conv.set_text(&format!(
        "DEC {}   HEX {}   BIN {}",
        format_base(v, Base::Dec),
        format_base(v, Base::Hex),
        format_base(v, Base::Bin)
    ));
}

/// Backspace one character.
pub fn backspace(ctx: &Rc<Ctx>) {
    ctx.just_evaled.set(false);
    let pos = ctx.entry.position();
    if pos > 0 {
        ctx.entry.delete_text(pos - 1, pos);
        ctx.entry.set_position(pos - 1);
    }
}

/// CE — erase the trailing token in one press: a whole number
/// run, a word (function or operator), or the single character.
pub fn clear_token(ctx: &Rc<Ctx>) {
    ctx.just_evaled.set(false);
    let t = ctx.entry.text().to_string();
    if t.is_empty() {
        return;
    }
    let chars: Vec<char> = t.chars().collect();
    let mut n = chars.len();
    let cls = |c: char| {
        if c.is_ascii_alphanumeric() || c == '.' || c == ',' {
            0u8
        } else if c == ' ' {
            1
        } else {
            2
        }
    };
    let kind = cls(chars[n - 1]);
    while n > 0 && cls(chars[n - 1]) == kind && kind != 2 {
        n -= 1;
    }
    if kind == 2 {
        n -= 1;
    }
    // Trailing whitespace left behind belongs to the token too.
    while n > 0 && chars[n - 1] == ' ' {
        n -= 1;
    }
    let keep: String = chars[..n].iter().collect();
    ctx.entry.set_text(&keep);
    ctx.entry.set_position(-1);
}

/// C — full clear including the conversion row.
pub fn clear_all(ctx: &Rc<Ctx>) {
    ctx.just_evaled.set(false);
    ctx.entry.set_text("");
    ctx.conv.set_text("");
}

/// ± — negate a numeric entry, prefix "-(" for expressions.
pub fn negate(ctx: &Rc<Ctx>) {
    ctx.just_evaled.set(false);
    let t = ctx.entry.text();
    if let Ok(v) = t.parse::<f64>() {
        ctx.entry.set_text(&format_result(-v));
    } else if !t.is_empty() {
        ctx.entry.set_text(&format!("-({t})"));
    }
    ctx.entry.set_position(-1);
}

/// Memory helpers — M+/M− evaluate the entry first when it is an
/// expression, so `5+3` M+ stores 8, exactly like a real machine.
fn entry_value(ctx: &Rc<Ctx>) -> Option<f64> {
    let t = ctx.entry.text();
    parser::eval(t.as_str(), ctx.angle.get(), ctx.base.get()).ok()
}

pub fn mem_clear(ctx: &Rc<Ctx>) {
    ctx.has_mem.set(false);
    ctx.mem.set(0.0);
}

pub fn mem_recall(ctx: &Rc<Ctx>) {
    if !ctx.has_mem.get() {
        return;
    }
    insert(ctx, &format_base(ctx.mem.get(), ctx.base.get()));
}

pub fn mem_add(ctx: &Rc<Ctx>, sign: f64) {
    if let Some(v) = entry_value(ctx) {
        ctx.mem.set(ctx.mem.get() + sign * v);
        ctx.has_mem.set(true);
    }
}

/// History file below the XDG state directory — the same place
/// every well-behaved Linux app keeps session state.
fn history_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state"))
        })?;
    Some(base.join("ragnar-calc").join("history"))
}

/// Load persisted history — tab-separated expression/result,
/// corrupt lines are simply skipped, never fatal.
pub fn history_load() -> Vec<(String, String)> {
    let Some(p) = history_path() else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(p) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .take(50)
        .collect()
}

/// Persist the current history — best effort, a failed write
/// must never disturb a calculation.
pub fn history_save(ctx: &Rc<Ctx>) {
    let Some(p) = history_path() else { return };
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body: String = ctx
        .history
        .borrow()
        .iter()
        .map(|(e, r)| format!("{e}\t{r}\n"))
        .collect();
    let _ = std::fs::write(p, body);
}
