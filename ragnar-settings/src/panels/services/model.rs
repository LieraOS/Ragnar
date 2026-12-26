// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — services panel: unit discovery model
// Copyright (C) 2026 LieraOS Project
//
// Live systemd service inventory: active states from
// `systemctl list-units`, enablement from `list-unit-files`,
// joined per unit. User services come from the user manager,
// system services from the system manager — never mixed, because
// the control paths differ (user units need no root).

use std::process::Command;

/// One service unit with the two states the panel manipulates.
#[derive(Debug, Clone)]
pub struct Unit {
    /// Unit file name, e.g. "cups.service".
    pub name: String,
    /// Human description from the unit file.
    pub description: String,
    /// Currently active (running or exited for oneshot).
    pub active: bool,
    /// systemd "active" sub-state text for the subtitle detail.
    pub sub: String,
    /// Enablement: enabled / disabled / static / masked / indirect…
    pub enablement: String,
    /// True when listed by the user manager.
    pub user_scope: bool,
}

/// Whether the unit's autostart can be toggled at all — static and
/// templated units have no [Install] wiring of their own; masked
/// units are hard-blocked.
pub fn toggleable(u: &Unit) -> bool {
    matches!(
        u.enablement.as_str(),
        "enabled" | "disabled" | "indirect" | "generated"
    )
}

fn scope_args(user: bool) -> Vec<&'static str> {
    if user {
        vec!["--user"]
    } else {
        vec![]
    }
}

/// Active states per unit name for one manager.
fn active_map(user: bool) -> std::collections::HashMap<String, (bool, String, String)> {
    let mut map = std::collections::HashMap::new();
    let mut c = Command::new("systemctl");
    for a in scope_args(user) {
        c.arg(a);
    }
    c.args([
        "list-units",
        "--type=service",
        "--all",
        "--no-pager",
        "--no-legend",
    ]);
    if let Ok(out) = c.output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 {
                continue;
            }
            let name = cols[0].to_string();
            let active = cols[2] == "active";
            let sub = cols[3].to_string();
            let desc = if cols.len() > 4 {
                cols[4..].join(" ")
            } else {
                String::new()
            };
            map.insert(name, (active, sub, desc));
        }
    }
    map
}

/// All service units of one manager, joined with live state.
pub fn units(user: bool) -> Vec<Unit> {
    let active = active_map(user);
    let mut out = Vec::new();
    let mut c = Command::new("systemctl");
    for a in scope_args(user) {
        c.arg(a);
    }
    c.args([
        "list-unit-files",
        "--type=service",
        "--no-pager",
        "--no-legend",
    ]);
    if let Ok(outp) = c.output() {
        for line in String::from_utf8_lossy(&outp.stdout).lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 2 {
                continue;
            }
            let name = cols[0].to_string();
            if name.ends_with("@.service") {
                continue; // templates are not instances — nothing to toggle
            }
            let enablement = cols[1].to_string();
            let (act, sub, desc) =
                active
                    .get(&name)
                    .cloned()
                    .unwrap_or((false, "inactive".into(), String::new()));
            out.push(Unit {
                description: desc,
                name,
                active: act,
                sub,
                enablement,
                user_scope: user,
            });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}
