// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — services panel: one unit row
// Copyright (C) 2026 LieraOS Project
//
// Row layout: unit name + description, then two labelled switches —
// running now, starts at boot. Units whose stop or disable ends the
// session or the boot render locked with the reason instead of
// switches, because a settings tool must never offer self-destruction.

use super::model::{toggleable, Unit};
use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{Box, Orientation};

/// Units that brick boot or session when stopped or disabled.
/// `user@` is matched by prefix because the uid varies.
const CRITICAL_EXACT: &[&str] = &[
    "systemd-journald.service",
    "systemd-udevd.service",
    "dbus.service",
    "dbus-broker.service",
    "display-manager.service",
    "lightdm.service",
    "systemd-logind.service",
    "systemd-user-sessions.service",
    "networking.service",
    "NetworkManager.service",
];

/// Whether stopping this unit means self-destruction.
fn critical(name: &str) -> bool {
    CRITICAL_EXACT.contains(&name) || name.starts_with("user@")
}

/// Build one row for `unit`; `on_change` repaints the list after a
/// successful write so the visible state is always the real one.
pub fn unit_row(u: &Unit, on_change: impl Fn() + 'static + Clone) -> gtk4::ListBoxRow {
    let inner = Box::new(Orientation::Horizontal, 12);
    for m in ["top", "bottom", "start", "end"] {
        inner.set_property(&format!("margin-{m}"), 10);
    }
    let texts = Box::new(Orientation::Vertical, 2);
    texts.set_hexpand(true);
    texts.set_valign(gtk4::Align::Center);
    let t = gtk4::Label::new(Some(&u.name));
    t.set_xalign(0.0);
    texts.append(&t);
    let state = match u.sub.as_str() {
        "running" => gettext("running"),
        "exited" => gettext("exited"),
        "dead" => gettext("stopped"),
        "inactive" => gettext("inactive"),
        "failed" => gettext("failed"),
        "waiting" => gettext("waiting"),
        other => other.to_string(),
    };
    let sub = if u.description.is_empty() {
        state
    } else {
        format!("{} — {}", u.description, state)
    };
    let s = gtk4::Label::new(Some(&sub));
    s.add_css_class("dim-label");
    s.add_css_class("caption");
    s.set_xalign(0.0);
    texts.append(&s);
    inner.append(&texts);

    if critical(&u.name) {
        let lock = gtk4::Label::new(Some(&gettext("System-critical")));
        lock.add_css_class("dim-label");
        lock.add_css_class("caption");
        lock.set_valign(gtk4::Align::Center);
        inner.append(&lock);
    } else {
        inner.append(&switch_box(u, true, on_change.clone()));
        inner.append(&switch_box(u, false, on_change));
    }
    let r = gtk4::ListBoxRow::new();
    r.set_child(Some(&inner));
    r
}

/// One labelled switch column: running-state or autostart-state.
/// After every control attempt the list repaints from live state —
/// a refused or cancelled polkit write can never leave the switch
/// showing a state the system does not have.
fn switch_box(u: &Unit, running: bool, on_change: impl Fn() + 'static) -> gtk4::Widget {
    let bx = Box::new(Orientation::Vertical, 2);
    bx.set_valign(gtk4::Align::Center);
    let lab = gtk4::Label::new(Some(&if running {
        gettext("Running")
    } else {
        gettext("Autostart")
    }));
    lab.add_css_class("caption");
    lab.add_css_class("dim-label");
    bx.append(&lab);
    let sw = gtk4::Switch::new();
    sw.set_halign(gtk4::Align::Center);
    if !running && !toggleable(u) {
        // static/masked units: autostart is not user-toggleable —
        // the switch explains itself by staying visibly inert.
        sw.set_sensitive(false);
        sw.set_tooltip_text(Some(&gettext("Not switchable (unit type)")));
    }
    sw.set_active(if running {
        u.active
    } else {
        u.enablement == "enabled"
    });
    let (name, user_scope) = (u.name.clone(), u.user_scope);
    sw.connect_state_set(move |_, on| {
        let res = if running {
            super::ctl::set_running(user_scope, &name, on)
        } else {
            super::ctl::set_enabled(user_scope, &name, on)
        };
        let _ = res;
        on_change();
        gtk4::glib::Propagation::Proceed
    });
    bx.append(&sw);
    bx.upcast()
}
