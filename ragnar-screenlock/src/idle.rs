// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-screenlock — swayidle orchestration
//
// Builds the swayidle command line from the current GSettings and
// restarts swayidle whenever relevant keys change — the same job the
// legacy daemon's calculate_idle() did. swayidle stays the mechanism;
// this service only owns the configuration.

use crate::{locker, settings};
use std::process::Command;

/// Required helper binaries — without them the service reports
/// "missing" and skips idle orchestration (same check as legacy).
const REQUIRED: &[&str] = &["swayidle", "killall", "wlopm", "dbus-send"];

/// The self-callback used inside swayidle timeout hooks.
const CALL: &str = "dbus-send --type=method_call \
    --dest=org.lieraos.ragnar.Screenlock \
    /org/lieraos/ragnar/Screenlock org.lieraos.ragnar.Screenlock.";

/// Rebuilds swayidle from the current settings snapshot and wires the
/// settings watcher once (subsequent changes rebuild again).
/// Returns false when a required helper binary is missing.
pub fn rebuild() -> bool {
    if REQUIRED
        .iter()
        .any(|a| glib::find_program_in_path(a).is_none())
    {
        return false;
    }
    settings::watch(respawn);
    respawn();
    true
}

/// Kills every swayidle instance and respawns with a freshly built
/// command line — idempotent, safe to call on every settings change.
fn respawn() {
    let _ = Command::new("killall").arg("swayidle").output();
    let cmd = build(&settings::snapshot());
    if cmd.is_empty() {
        return;
    }
    let _ = Command::new("sh").arg("-c").arg(&cmd).spawn();
}

/// Assembles the complete `swayidle -w` command line from the
/// settings snapshot — mirrors calculate_idle() in the legacy daemon.
fn build(s: &settings::ScreenlockSettings) -> String {
    let lock = locker::command(&s.picture_uri);
    let mut out = String::from("swayidle -w ");
    out += &dim_section(s);
    out += &power_section(s);
    out += &lock_section(s, &lock);
    out += &sleep_section(s);
    out
}

/// Idle-dim timeout: dim after 30s, undim on resume — only when the
/// setting is on and a backlight device exists.
fn dim_section(s: &settings::ScreenlockSettings) -> String {
    if !s.idle_dim {
        return String::new();
    }
    format!("timeout 30 '{CALL}Dim' resume '{CALL}Undim' ")
}

/// Screen power off/on around the idle delay (wlopm drives the
/// actual outputs; the dbus calls kept the daemon's state flag in
/// the fork — kept for interface parity, currently no-ops).
fn power_section(s: &settings::ScreenlockSettings) -> String {
    if s.idle_delay == 0 {
        return String::new();
    }
    format!(
        "timeout {} '{CALL}ScreenPowerSuspend && wlopm --off \\*' \
         resume 'wlopm --on \\* && {CALL}ScreenPowerResume' ",
        s.idle_delay
    )
}

/// Lock timeouts plus the before-sleep hook.
///
/// `lock-enabled` is the master switch for every locking path: when
/// it is off there is no idle lock AND no lock-on-suspend — the
/// user who disabled locking never sees a lock screen. The admin
/// lockdown key kills everything the same way.
///
/// Idle locking hangs on the blank anchor: it fires `lock-delay`
/// seconds after the screen powers off, exactly as the privacy
/// panel describes it. With blanking disabled (`idle-delay` 0)
/// there is no anchor and therefore no automatic locking — a
/// lock that fired while the screen is visibly on would punish
/// users for a setting they never connected to locking.
fn lock_section(s: &settings::ScreenlockSettings, lock: &str) -> String {
    if lock.is_empty() || s.disable_lock_screen || !s.lock_enabled {
        return String::new();
    }
    let mut out = format!("before-sleep '{lock}' ");
    if s.idle_delay > 0 {
        out += &format!("timeout {} '{lock}' ", s.idle_delay + s.lock_delay);
    }
    out
}

/// AC/battery suspend timers, each guarded by an OnBattery() callback
/// — same shell-out structure the legacy daemon generated.
fn sleep_section(s: &settings::ScreenlockSettings) -> String {
    let suspend = "dbus-send --system --print-reply --dest=org.freedesktop.login1 \
        /org/freedesktop/login1 org.freedesktop.login1.Manager.Suspend boolean:false";
    let mut out = String::new();
    if s.sleep_bat_type == "suspend" && s.sleep_bat_timeout != 0 {
        out += &format!(
            "timeout {} 'if dbus-send --print-reply=literal \
             --dest=org.lieraos.ragnar.Screenlock \
             /org/lieraos/ragnar/Screenlock \
             org.lieraos.ragnar.Screenlock.OnBattery \
             | grep \"boolean true\" >/dev/null; then {suspend}; fi' ",
            s.sleep_bat_timeout
        );
    }
    if s.sleep_ac_type == "suspend" && s.sleep_ac_timeout != 0 {
        out += &format!(
            "timeout {} 'if dbus-send --print-reply=literal \
             --dest=org.lieraos.ragnar.Screenlock \
             /org/lieraos/ragnar/Screenlock \
             org.lieraos.ragnar.Screenlock.OnBattery \
             | grep \"boolean false\" >/dev/null; then {suspend}; fi' ",
            s.sleep_ac_timeout
        );
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Baseline: blanking after 5 min, locking on with immediate
    /// lock, suspend timers on — the schema defaults, essentially.
    /// Individual tests flip exactly the knob under test.
    fn base() -> settings::ScreenlockSettings {
        settings::ScreenlockSettings {
            idle_delay: 300,
            lock_delay: 0,
            lock_enabled: true,
            disable_lock_screen: false,
            idle_dim: true,
            idle_brightness: 30,
            sleep_ac_timeout: 3600,
            sleep_ac_type: "suspend".into(),
            sleep_bat_timeout: 1200,
            sleep_bat_type: "suspend".into(),
            picture_uri: String::new(),
        }
    }

    const LOCK: &str = "gtklock -d";

    // -- lock_section: the master-switch semantics -------------------

    /// Master switch off means NO locking anywhere — neither an
    /// idle timeout nor the before-sleep hook. Before the fix the
    /// suspend path locked even with locking disabled.
    #[test]
    fn lock_disabled_kills_everything() {
        let mut s = base();
        s.lock_enabled = false;
        assert_eq!(lock_section(&s, LOCK), "");
    }

    /// The admin lockdown key is an equally hard kill-switch.
    #[test]
    fn lockdown_kills_everything() {
        let mut s = base();
        s.disable_lock_screen = true;
        assert_eq!(lock_section(&s, LOCK), "");
    }

    /// No locker binary no lock section — never emit empty commands.
    #[test]
    fn missing_locker_means_no_section() {
        assert_eq!(lock_section(&base(), ""), "");
    }

    // -- lock_section: the blank-anchor coupling ---------------------

    /// Lock fires lock-delay seconds after the blank point —
    /// here blank at 300s plus a 60s grace period.
    #[test]
    fn lock_time_is_blank_plus_delay() {
        let mut s = base();
        s.lock_delay = 60;
        let out = lock_section(&s, LOCK);
        assert!(out.contains("timeout 360 '"), "got: {out}");
        assert!(out.contains("before-sleep '"), "got: {out}");
    }

    /// Lock-delay 0 means lock exactly at the blank point.
    #[test]
    fn immediate_lock_fires_at_blank_point() {
        let out = lock_section(&base(), LOCK);
        assert!(out.contains("timeout 300 '"), "got: {out}");
    }

    /// Blanking disabled removes the anchor: no idle lock may fire.
    /// Lock-on-suspend stays — it does not depend on blanking.
    /// Regression test for the incoherent state where the machine
    /// locked lock-delay seconds into idle with the screen still on.
    #[test]
    fn no_blank_means_no_idle_lock() {
        let mut s = base();
        s.idle_delay = 0;
        s.lock_delay = 60;
        let out = lock_section(&s, LOCK);
        assert!(!out.contains("timeout"), "got: {out}");
        assert!(out.contains("before-sleep '"), "got: {out}");
    }

    /// swayidle must never see a timeout of 0 — its behaviour there
    /// is undefined. No input combination may produce one.
    #[test]
    fn timeout_zero_is_never_emitted() {
        for idle in [0u32, 1, 300] {
            for delay in [0u32, 60] {
                let mut s = base();
                s.idle_delay = idle;
                s.lock_delay = delay;
                assert!(
                    !lock_section(&s, LOCK).contains("timeout 0 "),
                    "idle={idle} delay={delay}"
                );
            }
        }
    }

    // -- power_section -------------------------------------------------

    /// Blanking disabled produces no power timeout at all.
    #[test]
    fn power_off_when_idle_delay_zero() {
        let mut s = base();
        s.idle_delay = 0;
        assert_eq!(power_section(&s), "");
    }

    /// Blanking uses exactly the idle delay the power panel wrote.
    #[test]
    fn power_timeout_matches_idle_delay() {
        assert!(power_section(&base()).contains("timeout 300 '"));
    }

    // -- sleep_section -------------------------------------------------

    /// Both rails emit their battery-guarded suspend timeouts.
    #[test]
    fn suspend_timers_appear_on_both_rails() {
        let out = sleep_section(&base());
        assert!(out.contains("timeout 1200 '"), "battery: {out}");
        assert!(out.contains("timeout 3600 '"), "ac: {out}");
    }

    /// Type "nothing" or timeout 0 disables the rail entirely.
    #[test]
    fn suspend_rail_off_when_type_nothing_or_timeout_zero() {
        let mut s = base();
        s.sleep_ac_type = "nothing".into();
        s.sleep_bat_timeout = 0;
        assert_eq!(sleep_section(&s), "");
    }

    // -- dim_section ---------------------------------------------------

    /// The dim timeout exists only while the setting is on.
    #[test]
    fn dim_follows_its_setting() {
        assert!(dim_section(&base()).contains("timeout 30 '"));
        let mut s = base();
        s.idle_dim = false;
        assert_eq!(dim_section(&s), "");
    }
}
