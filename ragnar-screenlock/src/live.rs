// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-screenlock — live-session detection
//
// A Debian Live boot carries `boot=live` as a kernel-command-line
// token (the ISO's bootappend-live sets it); installed systems never
// do. That one fact decides whether locking may exist at all: the
// live user is created without a password, so any lock screen there
// is not an inconvenience but a permanent lockout — the installer
// session must stay unlocked, unblanked and awake no matter what the
// power settings say.

use std::sync::OnceLock;

/// Whether this boot is a live session. The answer cannot change at
/// runtime, so the cmdline is read exactly once.
pub fn is_live_session() -> bool {
    static LIVE: OnceLock<bool> = OnceLock::new();
    *LIVE.get_or_init(|| {
        std::fs::read_to_string("/proc/cmdline")
            .map(|cmdline| has_live_token(&cmdline))
            .unwrap_or(false)
    })
}

/// True when `boot=live` appears as a whitespace-separated token —
/// exact-match parsing so lookalikes (`boot=live-image`,
/// `xboot=live`) can never masquerade as a live boot.
fn has_live_token(cmdline: &str) -> bool {
    cmdline.split_whitespace().any(|tok| tok == "boot=live")
}

#[cfg(test)]
mod tests {
    use super::has_live_token;

    /// The real ISO boot line must be detected — shape mirrors the
    /// bootappend-live in the image build configuration.
    #[test]
    fn detects_real_live_cmdline() {
        let cmdline = "BOOT_IMAGE=/live/vmlinuz boot=live components quiet splash \
                       noswap systemd.gpt_auto=0 locales=de_DE.UTF-8 username=live\n";
        assert!(has_live_token(cmdline));
    }

    /// Installed systems boot without the token — the whole feature
    /// hinges on never false-positive there.
    #[test]
    fn installed_system_is_not_live() {
        let cmdline = "BOOT_IMAGE=/vmlinuz root=UUID=abc ro quiet splash\n";
        assert!(!has_live_token(cmdline));
    }

    /// Lookalike parameters must not count — substring matching
    /// would false-positive on these.
    #[test]
    fn lookalikes_are_rejected() {
        assert!(!has_live_token("boot=live-image quiet"));
        assert!(!has_live_token("xboot=live quiet"));
        assert!(!has_live_token("boot=liverpool quiet"));
    }
}
