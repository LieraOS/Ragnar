// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "Mouse & Keyboard" panel
// Copyright (C) 2026 LieraOS Project
//
// libinput device tuning and XKB keyboard options, written into
// the compositor's rc.xml and applied via `labwc -r` — the same
// file labwc itself reads, so there is exactly one source of
// truth and nothing is duplicated. Sections are card-style boxed
// lists matching the rest of the settings hub.

use crate::i18n::msgid;
use crate::panels::rcxml;
use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{Box, ListBox, Orientation};

/// Whether a touchpad exists on this machine (sysfs check — no
/// libinput privileges needed).
fn has_touchpad() -> bool {
    std::fs::read_dir("/sys/class/input")
        .map(|rd| {
            rd.flatten().any(|e| {
                let n = e.path().join("name");
                std::fs::read_to_string(n)
                    .map(|s| s.to_lowercase().contains("touchpad"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = Box::new(Orientation::Vertical, 18);
    for m in ["top", "bottom", "start", "end"] {
        page.set_property(&format!("margin-{m}"), 24);
    }

    // ---------------- Mouse (non-touch devices) ----------------
    page.append(&section(&gettext("Mouse"), |card| {
        card.append(&switch_row(
            &gettext("Natural scrolling"),
            "non-touch",
            "naturalScroll",
        ));
        card.append(&switch_row(
            &gettext("Left-handed"),
            "non-touch",
            "leftHanded",
        ));
        card.append(&slider_row(
            &gettext("Pointer speed"),
            "non-touch",
            "pointerSpeed",
            -1.0,
            1.0,
            0.0,
        ));
        card.append(&choice_row(
            &gettext("Acceleration profile"),
            "non-touch",
            "accelProfile",
            &[("flat", "Flat"), ("adaptive", "Adaptive")],
        ));
        card.append(&switch_row(
            &gettext("Middle button emulation"),
            "non-touch",
            "middleEmulation",
        ));
        if crate::advanced::enabled() {
            card.append(&slider_row(
                &gettext("Double-click speed (ms)"),
                "mouse",
                "doubleClickTime",
                100.0,
                1000.0,
                500.0,
            ));
            card.append(&slider_row(
                &gettext("Scroll speed factor"),
                "non-touch",
                "scrollFactor",
                0.1,
                3.0,
                1.0,
            ));
        }
    }));

    // ---------------- Touchpad (only when present) -------------
    if has_touchpad() {
        page.append(&section(&gettext("Touchpad"), |card| {
            card.append(&switch_row(&gettext("Tap to click"), "touchpad", "tap"));
            card.append(&switch_row(
                &gettext("Natural scrolling"),
                "touchpad",
                "naturalScroll",
            ));
            card.append(&switch_row(
                &gettext("Disable while typing"),
                "touchpad",
                "disableWhileTyping",
            ));
            card.append(&slider_row(
                &gettext("Pointer speed"),
                "touchpad",
                "pointerSpeed",
                -1.0,
                1.0,
                0.0,
            ));
            if crate::advanced::enabled() {
                card.append(&switch_row(
                    &gettext("Tap and drag"),
                    "touchpad",
                    "tapAndDrag",
                ));
                card.append(&switch_row(&gettext("Drag lock"), "touchpad", "dragLock"));
                card.append(&switch_row(
                    &gettext("Three-finger drag"),
                    "touchpad",
                    "threeFingerDrag",
                ));
                card.append(&choice_row(
                    &gettext("Tap button mapping"),
                    "touchpad",
                    "tapButtonMap",
                    &[("lrm", "lrm"), ("lmr", "lmr")],
                ));
                card.append(&choice_row(
                    &gettext("Click method"),
                    "touchpad",
                    "clickMethod",
                    &[
                        ("clickfinger", msgid("Clickfinger")),
                        ("buttonAreas", msgid("Button areas")),
                        ("none", msgid("None")),
                    ],
                ));
                card.append(&choice_row(
                    &gettext("Scroll method"),
                    "touchpad",
                    "scrollMethod",
                    &[
                        ("twofinger", msgid("Two-finger")),
                        ("edge", msgid("Edge")),
                        ("onButtonDown", msgid("On button down")),
                        ("none", msgid("None")),
                    ],
                ));
            }
        }));
    }

    // ---------------- Keyboard -------------------------------
    page.append(&section(&gettext("Keyboard"), |card| {
        card.append(&layout_row());
        card.append(&slider_row(
            &gettext("Repeat rate"),
            "keyboard",
            "repeatRate",
            1.0,
            100.0,
            25.0,
        ));
        card.append(&slider_row(
            &gettext("Repeat delay (ms)"),
            "keyboard",
            "repeatDelay",
            100.0,
            1000.0,
            600.0,
        ));
        card.append(&choice_row(
            &gettext("Num lock on login"),
            "keyboard",
            "numlock",
            &[("on", "On"), ("off", "Off")],
        ));
        if crate::advanced::enabled() {
            card.append(&choice_row(
                &gettext("Remember layout per window"),
                "keyboard-attr",
                "layoutScope",
                &[("window", msgid("Per window")), ("global", msgid("Global"))],
            ));
        }
    }));

    // ---------------- Test + note -----------------------------
    let test = gtk4::Entry::builder()
        .placeholder_text(gettext("Test your keyboard here…"))
        .build();
    test.set_margin_top(6);
    page.append(&test);

    let note = gtk4::Label::new(Some(&gettext(
        "Changes are written to the compositor configuration and \
         applied immediately.",
    )));
    note.add_css_class("dim-label");
    note.set_xalign(0.0);
    note.set_wrap(true);
    page.append(&note);

    page.upcast()
}

/// Section heading + boxed-list card filled by `fill`.
fn section<F: Fn(&ListBox)>(title: &str, fill: F) -> gtk4::Widget {
    let v = Box::new(Orientation::Vertical, 8);
    let h = gtk4::Label::new(Some(title));
    h.add_css_class("heading");
    h.set_xalign(0.0);
    v.append(&h);
    let card = ListBox::new();
    card.set_selection_mode(gtk4::SelectionMode::None);
    card.add_css_class("boxed-list");
    fill(&card);
    v.append(&card);
    v.upcast()
}

/// Generic row: title left, control right.
fn row(title: &str, control: gtk4::Widget) -> gtk4::ListBoxRow {
    let inner = Box::new(Orientation::Horizontal, 12);
    for m in ["top", "bottom", "start", "end"] {
        inner.set_property(&format!("margin-{m}"), 10);
    }
    let t = gtk4::Label::new(Some(title));
    t.set_hexpand(true);
    t.set_xalign(0.0);
    t.set_valign(gtk4::Align::Center);
    inner.append(&t);
    control.set_valign(gtk4::Align::Center);
    inner.append(&control);
    let r = gtk4::ListBoxRow::new();
    r.set_child(Some(&inner));
    r
}

/// On/off mapped to yes/no — `scope` is a device category or
/// "keyboard".
fn switch_row(title: &str, scope: &str, key: &str) -> gtk4::ListBoxRow {
    let cur = get(scope, key).as_deref().unwrap_or("no") == "yes";
    let sw = gtk4::Switch::new();
    sw.set_active(cur);
    let (s, k) = (scope.to_string(), key.to_string());
    sw.connect_state_set(move |_, on| {
        set(&s, &k, if on { "yes" } else { "no" });
        gtk4::glib::Propagation::Proceed
    });
    row(title, sw.upcast())
}

/// Float slider mapped to a numeric rc key.
fn slider_row(title: &str, scope: &str, key: &str, lo: f64, hi: f64, def: f64) -> gtk4::ListBoxRow {
    let cur = get(scope, key)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(def);
    let sl = gtk4::Scale::with_range(Orientation::Horizontal, lo, hi, 0.05);
    sl.set_value(cur.clamp(lo, hi));
    sl.set_size_request(200, -1);
    sl.set_draw_value(true);
    let (s, k) = (scope.to_string(), key.to_string());
    sl.connect_value_changed(move |sc| set(&s, &k, &format!("{:.2}", sc.value())));
    row(title, sl.upcast())
}

/// Dropdown mapped to a text key.
fn choice_row(title: &str, scope: &str, key: &str, opts: &[(&str, &str)]) -> gtk4::ListBoxRow {
    let labels: Vec<&str> = opts.iter().map(|o| o.1).collect();
    let dd = gtk4::DropDown::from_strings(&labels);
    let cur = get(scope, key).unwrap_or_default();
    if let Some(i) = opts.iter().position(|o| o.0 == cur) {
        dd.set_selected(i as u32);
    }
    let (s, k) = (scope.to_string(), key.to_string());
    let ids: Vec<String> = opts.iter().map(|o| o.0.to_string()).collect();
    dd.connect_selected_notify(move |d| {
        if let Some(v) = ids.get(d.selected() as usize) {
            set(&s, &k, v);
        }
    });
    row(title, dd.upcast())
}

/// XKB layout dropdown (writes `<layout>` inside <keyboard>).
/// Offers the machine's complete canonical layout set — the same
/// list the language panel uses — instead of a hardcoded handful,
/// because the session compositor accepts every layout XKB knows.
/// A multi-layout value (comma-separated) or one outside the
/// canonical list is shown as-is so the user's setup is never
/// misrepresented or silently rewritten.
fn layout_row() -> gtk4::ListBoxRow {
    let layouts = crate::panels::common::xkb_layouts();
    // The live layout comes from the keyboard-layout service —
    // labwc reads XKB_DEFAULT_LAYOUT from the session environment
    // file, never from rc.xml; the service owns that file through
    // the compositor bridge.
    let cur = current_layout_dbus().unwrap_or_else(|| "de".into());
    let canonical = layouts.iter().any(|(c, _)| *c == cur);
    // Display labels: "description (code)" — the code disambiguates
    // variants sharing a description prefix.
    let mut labels: Vec<String> = layouts
        .iter()
        .map(|(c, d)| format!("{} ({})", d, c))
        .collect();
    let mut ids: Vec<String> = layouts.iter().map(|(c, _)| c.clone()).collect();
    if !canonical {
        labels.insert(0, cur.clone());
        ids.insert(0, cur.clone());
    }
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let dd = gtk4::DropDown::from_strings(&refs);
    dd.set_enable_search(true);
    if let Some(i) = ids.iter().position(|c| *c == cur) {
        dd.set_selected(i as u32);
    }
    dd.connect_selected_notify(move |d| {
        if let Some(id) = ids.get(d.selected() as usize) {
            set_layout_dbus(id);
        }
    });
    row(&gettext("Keyboard layout"), dd.upcast())
}

/// Read the active session layout from org.lieraos.ragnar.KeyboardLayout.
/// The service is the broker in front of the compositor bridge that
/// owns XKB_DEFAULT_LAYOUT in the session environment file.
fn current_layout_dbus() -> Option<String> {
    let out = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.lieraos.ragnar.KeyboardLayout",
            "--object-path",
            "/org/lieraos/ragnar/KeyboardLayout",
            "--method",
            "org.freedesktop.DBus.Properties.Get",
            "org.lieraos.ragnar.KeyboardLayout",
            "CurrentLayout",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    let a = s.find('\'')? + 1;
    let b = s.rfind('\'')?;
    (b > a).then(|| s[a..b].to_string())
}

/// Request a layout change through the service — the bridge writes
/// the environment file, reloads the compositor and syncs localed.
/// The value is single-quoted for the GVariant text parser because
/// multi-layout strings contain commas.
fn set_layout_dbus(layout: &str) {
    let _ = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.lieraos.ragnar.KeyboardLayout",
            "--object-path",
            "/org/lieraos/ragnar/KeyboardLayout",
            "--method",
            "org.lieraos.ragnar.KeyboardLayout.SetKeyboardLayout",
        ])
        .arg(format!("'{layout}'"))
        .output();
}

/// Read helper: "keyboard" scope → keyboard block, "mouse" → the
/// top-level <mouse> section, "keyboard-attr" → attribute on the
/// <keyboard> element itself, otherwise a device category.
fn get(scope: &str, key: &str) -> Option<String> {
    match scope {
        "keyboard" => rcxml::get_keyboard(key),
        "mouse" => rcxml::get_section("mouse", key),
        "keyboard-attr" => rcxml::get_attr("keyboard", key),
        _ => rcxml::get_device(scope, key),
    }
}

/// Write helper + live reload.
fn set(scope: &str, key: &str, val: &str) {
    match scope {
        "keyboard" => rcxml::set_keyboard(key, val),
        "mouse" => rcxml::set_section("mouse", key, val),
        "keyboard-attr" => rcxml::set_attr("keyboard", key, val),
        _ => rcxml::set_device(scope, key, val),
    }
    rcxml::reload();
}
