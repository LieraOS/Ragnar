// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-calc — atoms of the parser: numbers, names, units.
// Split from mod.rs only for the file-size budget; child-module
// privacy sees Parser's fields either way.

use super::{Base, Parser, PVal};

impl Parser {
    /// Read a bare unit word (letters only) without consuming
    /// unless at least one letter is present.
    pub(crate) fn unit_word(&mut self) -> Option<String> {
        self.skip_ws();
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.pos += 1;
        }
        if start == self.pos {
            return None;
        }
        Some(
            self.chars[start..self.pos]
                .iter()
                .collect::<String>()
                .to_lowercase(),
        )
    }

    /// Numeric literal: 0x/0b/0o prefixes always win; otherwise
    /// the input base decides, decimal with ',' or '.' separators.
    pub(crate) fn number(&mut self) -> Result<PVal, String> {
        if self.peek() == Some('0')
            && matches!(self.peek_at(1), Some('x') | Some('X'))
        {
            self.pos += 2;
            return self.radix(16);
        }
        if self.peek() == Some('0')
            && matches!(self.peek_at(1), Some('b') | Some('B'))
        {
            self.pos += 2;
            return self.radix(2);
        }
        if self.peek() == Some('0')
            && matches!(self.peek_at(1), Some('o') | Some('O'))
        {
            self.pos += 2;
            return self.radix(8);
        }
        if self.base == Base::Hex {
            return self.radix(16);
        }
        if self.base == Base::Bin {
            return self.radix(2);
        }
        let start = self.pos;
        let mut seen_sep = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if (c == '.' || c == ',') && !seen_sep {
                seen_sep = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if start == self.pos {
            return Err(format!("expected number at {}", start));
        }
        let text: String = self.chars[start..self.pos]
            .iter()
            .map(|c| if *c == ',' { '.' } else { *c })
            .collect();
        text.parse::<f64>()
            .map(|v| (v, false))
            .map_err(|e| e.to_string())
    }

    pub(crate) fn radix(&mut self, radix: u32) -> Result<PVal, String> {
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_digit(radix)) {
            self.pos += 1;
        }
        if start == self.pos {
            return Err(format!("expected base-{radix} digits at {start}"));
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        i64::from_str_radix(&text, radix)
            .map(|v| (v as f64, false))
            .map_err(|e| e.to_string())
    }

}
