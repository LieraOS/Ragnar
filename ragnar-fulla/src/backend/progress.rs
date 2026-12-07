// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Progress parsing for 7z worker output. Measured reality: 7z
//! updates its percentage in-place using backspace characters, so
//! the byte stream is control-character soup. The robust reading is
//! simply the LAST percentage visible in the accumulated output —
//! progress is monotone by nature, control characters cannot fake
//! a higher number.

/// Extract the latest percentage from accumulated 7z output bytes —
/// tolerant of backspaces, carriage returns and partial writes.
pub fn latest_percent(blob: &[u8]) -> Option<u8> {
    let text = String::from_utf8_lossy(blob);
    let mut best: Option<u8> = None;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            // Walk back over up to three digits — value and count
            // are separate variables, because a first digit of 3+
            // must not end the walk after a single step.
            let mut j = i;
            let mut value = 0u32;
            let mut count = 0u32;
            let mut mult = 1u32;
            while j > 0 && count < 3 && bytes[j - 1].is_ascii_digit() {
                value += (bytes[j - 1] - b'0') as u32 * mult;
                mult *= 10;
                count += 1;
                j -= 1;
            }
            if count > 0 && value <= 100 {
                best = Some(value as u8);
            }
        }
        i += 1;
    }
    best
}

/// The filename currently being processed, when 7z prints one —
/// progress lines look like ` 12% 34 - path/to/file`.
pub fn current_file(blob: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(blob);
    text.rsplit(['\n', '\r'])
        .map(str::trim)
        .filter(|l| l.contains('%'))
        .find_map(|l| l.split(" - ").nth(1).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_last_percent_amid_control_chars() {
        let blob = b"  0%\x08\x08\x08  5%\x08\x08\x08 23% 10 - sub/zwei.txt\r\n";
        assert_eq!(latest_percent(blob), Some(23));
    }

    #[test]
    fn never_exceeds_hundred() {
        assert_eq!(latest_percent(b"100%"), Some(100));
        assert_eq!(latest_percent(b"garbage"), None);
    }

    #[test]
    fn extracts_current_file() {
        let blob = b" 23% 10 - sub/zwei.txt\r";
        assert_eq!(current_file(blob).as_deref(), Some("sub/zwei.txt"));
    }
}
