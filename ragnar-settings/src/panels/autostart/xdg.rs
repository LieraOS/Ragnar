// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — autostart panel: XDG autostart entries
// Copyright (C) 2026 LieraOS Project
//
// Lists every XDG autostart entry (system /etc/xdg/autostart plus
// user ~/.config/autostart) with a switch. The mechanism is the
// freedesktop standard: disabling a system entry writes a user-side
// override carrying Hidden=true; re-enabling drops the override
// again. User-owned entries toggle Hidden in place.

use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{Box, Orientation};
use std::path::PathBuf;

/// One autostart .desktop entry with its effective state.
struct Entry {
    /// Desktop file id (filename).
    id: String,
    /// Name= value, falls back to the id.
    name: String,
    /// Exec= value, shown dimmed.
    exec: String,
    /// true when this file lives in the user dir (override or own).
    user_owned: bool,
    /// Effective enabled state after system+user resolution.
    enabled: bool,
}

/// Session-critical autostart entries hidden from the list —
/// flipping these would break the desktop (compositor bridge,
/// portal stack, polkit agent, keyring, display/notify services).
/// Substring match against the desktop-file id.
const HIDDEN: &[&str] = &[
    "org.lieraos.ragnar.",
    "ragnar",
    "liera-automount",
    "lieratask-hotkey",
    "cinnamon-settings-daemon",
    "gnome-keyring",
    "at-spi",
    "xdg-user-dirs",
    "pulseaudio",
    "pipewire",
    "geoclue",
    "org.gnome.SettingsDaemon",
    "org.gnome.Evolution-alarm-notify",
    "lieraos-installer",
    "liera-first-run",
];

/// Whether an entry id is user-toggleable at all.
fn toggleable(id: &str) -> bool {
    !HIDDEN.iter().any(|h| id.contains(h))
}

/// User autostart dir.
fn user_dir() -> PathBuf {
    let mut p = gtk4::glib::user_config_dir();
    p.push("autostart");
    p
}

/// Read a key from a .desktop file's [Desktop Entry] section.
fn key(path: &PathBuf, want: &str) -> Option<String> {
    std::fs::read_to_string(path).ok().and_then(|s| {
        s.lines()
            .find(|l| l.starts_with(&format!("{want}=")))
            .and_then(|l| l.split_once('=').map(|(_, v)| v.trim().to_string()))
    })
}

/// Collect entries — user dir overlays system dir by filename.
fn collect() -> Vec<Entry> {
    let mut by_id: std::collections::BTreeMap<String, Entry> = Default::default();
    let udir = user_dir();
    for (dir, user_owned) in [(PathBuf::from("/etc/xdg/autostart"), false), (udir, true)] {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x != "desktop").unwrap_or(true) {
                continue;
            }
            let id = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if !toggleable(&id) {
                continue;
            }
            let hidden = key(&p, "Hidden").as_deref() == Some("true");
            let xg = key(&p, "X-GNOME-Autostart-enabled").as_deref() == Some("false");
            let name = key(&p, "Name")
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| id.clone());
            let exec = key(&p, "Exec").unwrap_or_default();
            match by_id.get_mut(&id) {
                // User file overrides the system entry's state.
                Some(prev) if user_owned => {
                    prev.enabled = !(hidden || xg);
                    prev.user_owned = true;
                }
                // Only insert when not already seen — first win keeps
                // the user copy's name/exec too.
                None => {
                    by_id.insert(
                        id.clone(),
                        Entry {
                            id,
                            name,
                            exec,
                            user_owned,
                            enabled: !(hidden || xg),
                        },
                    );
                }
                _ => {}
            }
        }
    }
    by_id.into_values().collect()
}

/// One row per entry: name, dimmed exec line, switch on the right.
fn entry_row(e: &Entry) -> gtk4::ListBoxRow {
    let inner = Box::new(Orientation::Horizontal, 12);
    for m in ["top", "bottom", "start", "end"] {
        inner.set_property(&format!("margin-{m}"), 10);
    }
    let texts = Box::new(Orientation::Vertical, 2);
    texts.set_hexpand(true);
    texts.set_valign(gtk4::Align::Center);
    let t = gtk4::Label::new(Some(&e.name));
    t.set_xalign(0.0);
    texts.append(&t);
    if !e.exec.is_empty() {
        let x = gtk4::Label::new(Some(&e.exec));
        x.add_css_class("dim-label");
        x.add_css_class("caption");
        x.set_xalign(0.0);
        x.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        texts.append(&x);
    }
    inner.append(&texts);

    let sw = gtk4::Switch::new();
    sw.set_active(e.enabled);
    sw.set_valign(gtk4::Align::Center);
    let id = e.id.clone();
    sw.connect_state_set(move |_, on| {
        toggle(&id, on);
        gtk4::glib::Propagation::Proceed
    });
    inner.append(&sw);

    let row = gtk4::ListBoxRow::new();
    row.set_child(Some(&inner));
    row
}

/// Toggle entry `id`: system files get a Hidden override written
/// into the user dir; user-owned files flip Hidden in place.
fn toggle(id: &str, enable: bool) {
    let upath = user_dir().join(id);
    let spath = PathBuf::from("/etc/xdg/autostart").join(id);
    if upath.exists() {
        // User copy already exists — set/clear its Hidden flag,
        // remove the file entirely when it only carried the flag.
        let body = std::fs::read_to_string(&upath).unwrap_or_default();
        let mut out: Vec<String> = Vec::new();
        let mut wrote = false;
        for l in body.lines() {
            if l.starts_with("Hidden=") {
                out.push(format!("Hidden={}", !enable));
                wrote = true;
            } else {
                out.push(l.to_string());
            }
        }
        if !wrote {
            out.push(format!("Hidden={}", !enable));
        }
        let _ = std::fs::write(&upath, out.join("\n") + "\n");
        return;
    }
    if enable || !spath.exists() {
        return; // nothing to override, or no source at all
    }
    // Disable a system entry — user override with Hidden=true.
    if let Some(d) = upath.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut body = std::fs::read_to_string(&spath).unwrap_or_default();
    if !body.ends_with('\n') {
        body.push('\n');
    }
    body.push_str("Hidden=true\n");
    let _ = std::fs::write(&upath, body);
}

/// The card listing every toggleable XDG autostart entry.
pub fn card() -> gtk4::Widget {
    let card = common::card();
    for e in collect() {
        card.append(&entry_row(&e));
    }
    let note = common::note(&gettext(
        "Disabled entries are hidden per user — the system file is \
         never modified.",
    ));
    let b = Box::new(Orientation::Vertical, 8);
    b.append(&card);
    b.append(&note);
    b.upcast()
}
