// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — expression evaluator.
//
// Recursive-descent parser over the raw input text. Precedence,
// lowest to highest:
//   or  |  xor  |  and  |  shifts  |  + -  |  * / mod  |
//   unary - + not ~  |  ^ (right associative, binds TIGHTER than
//   unary minus so -3^2 = -9)  |  postfix % !  |  atoms
//
// Percent is context aware, the way every real calculator treats
// it: `200+10%` is 220 and `200-10%` is 180, while a bare `50%`
// is 0.5 and inside multiplication `200*10%` is 20. Unclosed
// parentheses at end of input are closed implicitly, because no
// human being types the closing paren after a function key.
// Bitwise operators and 0x/0b/0o literals serve programmer mode;
// in hex input mode bare letter-digit runs read as hex numbers.

/// Whether sin/cos/tan interpret their argument as degrees.
#[derive(Clone, Copy, PartialEq)]
pub enum AngleMode {
    Radians,
    Degrees,
}

/// Input base for bare number tokens — programmer mode switches
/// this; standard and scientific stay decimal.
#[derive(Clone, Copy, PartialEq)]
pub enum Base {
    Dec,
    Hex,
    Bin,
}


/// Evaluate an expression string. The error text only matters for
/// debugging — the caller shows a generic localized "Fehler".
pub fn eval(input: &str, mode: AngleMode, base: Base) -> Result<f64, String> {
    // Implicitly close parens the user never typed.
    let opens = input.matches(['(', '[']).count();
    let closes = input.matches([')', ']']).count();
    let fixed = if opens > closes {
        format!("{}{}", input, ")".repeat(opens - closes))
    } else {
        input.to_string()
    };
    let mut p = Parser {
        chars: fixed.chars().collect(),
        pos: 0,
        mode,
        base,
    };
    let (mut v, pct) = p.bitor()?;
    p.skip_ws();
    // Optional trailing conversion: `<expr> <unit> in <unit>`.
    if p.pos < p.chars.len() {
        let save = p.pos;
        if let Some(u) = p.unit_word() {
            if p.eat_word("in") {
                if let Some(t) = p.unit_word() {
                    p.skip_ws();
                    if p.pos == p.chars.len() {
                        v = convert(v, &u, &t)?;
                        return finish(v);
                    }
                }
            }
        }
        p.pos = save;
        return Err(format!("trailing input at {}", p.pos));
    }
    finish(if pct { v / 100.0 } else { v })
}

fn finish(v: f64) -> Result<f64, String> {
    if v.is_nan() {
        return Err("not a number".into());
    }
    Ok(v)
}

pub(crate) struct Parser {
    chars: Vec<char>,
    pos: usize,
    mode: AngleMode,
    base: Base,
}

/// Every precedence level yields (value, pct) — pct marks a value
/// that is nothing but a single unresolved percent atom, so an
/// enclosing + or - can treat it as a fraction of its left side.
pub(crate) type PVal = (f64, bool);

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, off: usize) -> Option<char> {
        self.chars.get(self.pos + off).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ')) {
            self.pos += 1;
        }
    }

    /// Accept `ch` if next; honours the typographic variants the
    /// keypad inserts (× ÷ −).
    fn eat(&mut self, ch: char) -> bool {
        self.skip_ws();
        let got = self.peek();
        let m = got == Some(ch)
            || (ch == '*' && got == Some('×'))
            || (ch == '/' && got == Some('÷'))
            || (ch == '-' && got == Some('−'));
        if m {
            self.pos += 1;
        }
        m
    }

    /// Consume a word operator at a word boundary.
    fn eat_word(&mut self, word: &str) -> bool {
        self.skip_ws();
        let end = self.pos + word.chars().count();
        if end > self.chars.len() {
            return false;
        }
        if self.chars[self.pos..end].iter().collect::<String>() != word {
            return false;
        }
        // No letter or digit may follow — "mod3x" is not "mod".
        if matches!(self.chars.get(end), Some(c) if c.is_ascii_alphanumeric()) {
            return false;
        }
        self.pos = end;
        true
    }

    /// add — the percent context lives here: `a + b%` means
    /// a + a·b/100, symmetrically for minus. Any other use of the
    /// operand resolves the percent plainly as b/100.
    fn add(&mut self) -> Result<PVal, String> {
        let (mut v, mut pct) = self.mul()?;
        loop {
            let plus = self.eat('+');
            if !plus && !self.eat('-') {
                return Ok((v, pct));
            }
            // The operation consumes the accumulator — a still
            // unresolved percent on the left turns plain x/100.
            if pct {
                v /= 100.0;
                pct = false;
            }
            let (r, rp) = self.mul()?;
            let operand = if rp { v * r / 100.0 } else { r };
            if plus {
                v += operand;
            } else {
                v -= operand;
            }
        }
    }

    fn mul(&mut self) -> Result<PVal, String> {
        let (mut v, mut pct) = self.unary()?;
        loop {
            if self.eat('*') {
                let (r, rp) = self.unary()?;
                v *= if rp { r / 100.0 } else { r };
                pct = false;
            } else if self.eat('/') {
                let (r, rp) = self.unary()?;
                let d = if rp { r / 100.0 } else { r };
                if d == 0.0 {
                    return Err("division by zero".into());
                }
                v /= d;
                pct = false;
            } else if self.eat_word("mod") {
                let (r, rp) = self.unary()?;
                let d = if rp { r / 100.0 } else { r };
                if d == 0.0 {
                    return Err("modulo by zero".into());
                }
                v %= d;
                pct = false;
            } else {
                // The flag only survives if this term was a single
                // unresolved percent atom — the 10% in 200+10%.
                let keep = pct;
                return Ok((v, keep));
            }
        }
    }

    /// unary minus binds LOOSER than power: -3^2 is -(3^2) = -9.
    fn unary(&mut self) -> Result<PVal, String> {
        if self.eat('-') {
            let (v, _) = self.unary()?;
            return Ok((-v, false));
        }
        if self.eat('+') {
            return self.unary();
        }
        if self.eat_word("not") || self.eat('~') {
            let (v, _) = self.unary()?;
            if v.fract() != 0.0 || v.abs() > 9.0e15 {
                return Err("bitwise operators need integers".into());
            }
            return Ok(((!(v as i64)) as f64, false));
        }
        self.power()
    }

    /// power := postfix ('^' unary)? — right associative; the
    /// exponent is a full unary so 2^-3 works.
    fn power(&mut self) -> Result<PVal, String> {
        let (base, pct) = self.postfix()?;
        if self.eat('^') {
            let (exp, ep) = self.unary()?;
            let e = if ep { exp / 100.0 } else { exp };
            let r = base.powf(e);
            if r.is_nan() {
                return Err("invalid power".into());
            }
            return Ok((r, false));
        }
        Ok((base, pct))
    }

    /// postfix := atom ('%' | '!')*  — percent stays UNRESOLVED
    /// (flagged, not yet divided) so the additive level can apply
    /// calculator semantics; factorial resolves immediately.
    fn postfix(&mut self) -> Result<PVal, String> {
        let (mut v, _) = self.atom()?;
        let mut pct = false;
        loop {
            if self.eat('%') {
                if pct {
                    // x%% — resolve the inner one, then re-flag
                    v /= 100.0;
                }
                pct = true;
            } else if self.eat('!') {
                let x = if pct { v / 100.0 } else { v };
                if x < 0.0 || x.fract() != 0.0 || x > 170.0 {
                    return Err("factorial of non-integer or too large".into());
                }
                v = (1..=x as u64).product::<u64>() as f64;
                pct = false;
            } else {
                return Ok((v, pct));
            }
        }
    }

    fn atom(&mut self) -> Result<PVal, String> {
        self.skip_ws();
        match self.peek() {
            Some('(') => {
                self.pos += 1;
                let v = self.bitor()?;
                if !self.eat(')') {
                    return Err("missing ')'".into());
                }
                Ok(v)
            }
            Some(c) if c.is_ascii_alphabetic() || c == 'π' => self.named(),
            Some(c) if c.is_ascii_digit() || c == '.' || c == ',' => self.number(),
            _ => Err(format!("unexpected input at {}", self.pos)),
        }
    }

    /// Identifiers: constants, functions — and in hex input mode
    /// letter-digit runs that are no known word read as hex.
    fn named(&mut self) -> Result<PVal, String> {
        if self.eat('π') {
            return Ok((std::f64::consts::PI, false));
        }
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric()) {
            self.pos += 1;
        }
        let name: String = self.chars[start..self.pos].iter().collect();
        let lower = name.to_lowercase();
        match lower.as_str() {
            "pi" => return Ok((std::f64::consts::PI, false)),
            "inf" | "infinity" => return Ok((f64::INFINITY, false)),
            "e" if self.base != Base::Hex => return Ok((std::f64::consts::E, false)),
            _ => {}
        }
        // Hex mode: a pure hex-digit run is a number, not a name —
        // but only when no argument parenthesis follows (else it
        // is a function call like the user typed it).
        if self.base == Base::Hex
            && !name.is_empty()
            && lower.chars().all(|c| c.is_ascii_hexdigit())
            && self.peek() != Some('(')
        {
            return i64::from_str_radix(&lower, 16)
                .map(|v| (v as f64, false))
                .map_err(|e| e.to_string());
        }
        self.skip_ws();
        if !self.eat('(') {
            return Err(format!("unknown name '{name}'"));
        }
        let (arg, ap) = self.bitor()?;
        let arg = if ap { arg / 100.0 } else { arg };
        if !self.eat(')') {
            return Err("missing ')'".into());
        }
        Ok((self.apply(&lower, arg)?, false))
    }

    /// Apply a known function name to its argument.
    fn apply(&self, name: &str, arg: f64) -> Result<f64, String> {
        let rad = if self.mode == AngleMode::Degrees {
            arg.to_radians()
        } else {
            arg
        };
        let r = match name {
            "sin" => rad.sin(),
            "cos" => rad.cos(),
            "tan" => rad.tan(),
            "asin" => {
                let a = arg.asin();
                if self.mode == AngleMode::Degrees { a.to_degrees() } else { a }
            }
            "acos" => {
                let a = arg.acos();
                if self.mode == AngleMode::Degrees { a.to_degrees() } else { a }
            }
            "atan" => {
                let a = arg.atan();
                if self.mode == AngleMode::Degrees { a.to_degrees() } else { a }
            }
            "ln" => arg.ln(),
            "log" => arg.log10(),
            "exp" => arg.exp(),
            "sqrt" => arg.sqrt(),
            "abs" => arg.abs(),
            _ => return Err(format!("unknown function '{name}'")),
        };
        if r.is_nan() {
            return Err(format!("'{name}' out of domain"));
        }
        Ok(r)
    }
}

mod atoms;
mod bits;
mod units;
use units::convert;
