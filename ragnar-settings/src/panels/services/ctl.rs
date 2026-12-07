// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — services panel: unit control actions
// Copyright (C) 2026 LieraOS Project
//
// start/stop and enable/disable for one unit. User units run
// unprivileged against the user manager; system units go through
// pkexec, so polkit decides interactively — no silent privilege.

use std::process::Command;

/// Run one control action; returns stderr text on failure.
fn run(user_scope: bool, action: &str, unit: &str) -> Result<(), String> {
    let mut c = if user_scope {
        let mut c = Command::new("systemctl");
        c.arg("--user");
        c
    } else {
        // pkexec carries the whole command as arguments of sh so
        // systemctl needs no service-specific policykit rules.
        let mut c = Command::new("pkexec");
        c.arg("systemctl");
        c
    };
    c.arg(action).arg(unit);
    match c.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// Start or stop the unit now.
pub fn set_running(user_scope: bool, unit: &str, on: bool) -> Result<(), String> {
    run(user_scope, if on { "start" } else { "stop" }, unit)
}

/// Enable or disable autostart of the unit.
pub fn set_enabled(user_scope: bool, unit: &str, on: bool) -> Result<(), String> {
    run(user_scope, if on { "enable" } else { "disable" }, unit)
}
