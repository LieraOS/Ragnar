// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — bitwise precedence levels of the parser.
//
// or | xor | and | shifts sit at the very bottom of precedence,
// below addition, the way C orders them. Split from mod.rs only
// to honour the project's file-size budget — the levels are one
// coherent group. Child-module privacy sees Parser's fields.

use super::{Parser, PVal};

impl Parser {
    /// Bitwise helper: both operands must be integral.
    pub(crate) fn ints(a: f64, b: f64) -> Result<(i64, i64), String> {
        if a.fract() != 0.0 || b.fract() != 0.0 || a.abs() > 9.0e15 || b.abs() > 9.0e15 {
            return Err("bitwise operators need integers".into());
        }
        Ok((a as i64, b as i64))
    }

    /// expr level 1: or
    pub(crate) fn bitor(&mut self) -> Result<PVal, String> {
        let (mut v, mut pct) = self.bitxor()?;
        loop {
            if self.eat_word("or") || self.eat('|') {
                let (mut r, rp) = self.bitxor()?;
                if pct { v /= 100.0; pct = false; }
                if rp { r /= 100.0; }
                let (a, b) = Self::ints(v, r)?;
                v = (a | b) as f64;
            } else {
                return Ok((v, pct));
            }
        }
    }

    pub(crate) fn bitxor(&mut self) -> Result<PVal, String> {
        let (mut v, mut pct) = self.bitand()?;
        loop {
            if self.eat_word("xor") {
                let (mut r, rp) = self.bitand()?;
                if pct { v /= 100.0; pct = false; }
                if rp { r /= 100.0; }
                let (a, b) = Self::ints(v, r)?;
                v = (a ^ b) as f64;
            } else {
                return Ok((v, pct));
            }
        }
    }

    pub(crate) fn bitand(&mut self) -> Result<PVal, String> {
        let (mut v, mut pct) = self.shift()?;
        loop {
            if self.eat_word("and") || self.eat('&') {
                let (mut r, rp) = self.shift()?;
                if pct { v /= 100.0; pct = false; }
                if rp { r /= 100.0; }
                let (a, b) = Self::ints(v, r)?;
                v = (a & b) as f64;
            } else {
                return Ok((v, pct));
            }
        }
    }

    pub(crate) fn shift(&mut self) -> Result<PVal, String> {
        let (mut v, mut pct) = self.add()?;
        loop {
            if self.eat_word("shl") || self.eat_str("<<") {
                let (mut r, rp) = self.add()?;
                if pct { v /= 100.0; pct = false; }
                if rp { r /= 100.0; }
                let (a, b) = Self::ints(v, r)?;
                if !(0..64).contains(&b) {
                    return Err("shift out of range".into());
                }
                v = (a << b) as f64;
            } else if self.eat_word("shr") || self.eat_str(">>") {
                let (mut r, rp) = self.add()?;
                if pct { v /= 100.0; pct = false; }
                if rp { r /= 100.0; }
                let (a, b) = Self::ints(v, r)?;
                if !(0..64).contains(&b) {
                    return Err("shift out of range".into());
                }
                v = (a >> b) as f64;
            } else {
                return Ok((v, pct));
            }
        }
    }

    pub(crate) fn eat_str(&mut self, s: &str) -> bool {
        self.skip_ws();
        let end = self.pos + s.chars().count();
        if end <= self.chars.len() && self.chars[self.pos..end].iter().collect::<String>() == s {
            self.pos = end;
            true
        } else {
            false
        }
    }

}
