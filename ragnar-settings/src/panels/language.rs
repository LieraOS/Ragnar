// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "Region & Language" panel
// Copyright (C) 2026 LieraOS Project
//
// System locale configuration through systemd-localed
// (org.freedesktop.locale1) — the same polkit-authorised D-Bus
// mechanism GNOME settings use. Covers the display language
// (LANG) and the formats locale (LC_TIME/NUMERIC/MEASUREMENT).
// Keyboard layout belongs to the Mouse & Keyboard panel; the
// console keymap row shows the VC Keymap state for completeness.

use gettextrs::gettext;
use gtk4::prelude::*;
use gtk4::{Box, ListBox, Orientation};
use std::process::Command;

const BUS: &str = "org.freedesktop.locale1";
const OBJ: &str = "/org/freedesktop/locale1";

/// Locales worth showing in the language dropdown — full UTF-8 set
/// for common UI languages plus whatever is currently configured.
fn ui_locales(cur: &str) -> Vec<String> {
    let mut v: Vec<String> = Command::new("localectl")
        .arg("list-locales")
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if !cur.is_empty() && !v.contains(&cur.to_string()) {
        v.push(cur.to_string());
        v.sort();
    }
    v
}

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = Box::new(Orientation::Vertical, 18);
    for m in ["top", "bottom", "start", "end"] {
        page.set_property(&format!("margin-{m}"), 24);
    }
    let heading = gtk4::Label::new(Some(&gettext("Region & Language")));
    heading.add_css_class("heading");
    heading.set_xalign(0.0);
    page.append(&heading);

    let card = ListBox::new();
    card.set_selection_mode(gtk4::SelectionMode::None);
    card.add_css_class("boxed-list");

    // Current locale assignments, e.g. LANG=de_DE.UTF-8.
    let status = Command::new("localectl")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let lang = extract(&status, "LANG=").unwrap_or_else(|| "C.UTF-8".into());
    let formats = ["LC_TIME=", "LC_NUMERIC=", "LC_MEASUREMENT="]
        .iter()
        .find_map(|k| extract(&status, k))
        .unwrap_or_else(|| lang.clone());

    let locales = ui_locales(&lang);

    // -- Row: system language (LANG) --------------------------------------
    card.append(&locale_row(
        &gettext("Language"),
        &gettext("Menus, dialogs and messages"),
        &lang,
        &locales,
        "LANG",
    ));

    // -- Row: formats (LC_TIME + NUMERIC + MEASUREMENT) --------------------
    card.append(&locale_row(
        &gettext("Formats"),
        &gettext("Date, numbers and measurement units"),
        &formats,
        &locales,
        "LC_TIME|LC_NUMERIC|LC_MEASUREMENT",
    ));

    // -- System keyboard layout (drives the text console) -----------------
    // Debian generates the console keymap at boot from the XKB layout
    // in /etc/default/keyboard (console-setup + ckbcomp), so the
    // canonical switch is the system XKB layout itself — written via
    // localed's SetX11Keyboard with conversion, never a file edit.
    let x11 = extract(&status, "X11 Layout:").unwrap_or_else(|| "—".into());
    card.append(&keymap_row());

    // The X11 layout lives in the Mouse & Keyboard panel: instead of
    // a textual hint the row IS the way there — value plus chevron,
    // the whole row activates the jump.
    let jump = jump_row(&gettext("Keyboard layout"), &x11);
    card.append(&jump);
    {
        let jump = jump.clone();
        card.connect_row_activated(move |_, row| {
            if row == &jump {
                crate::ui::nav::navigate_to("input");
            }
        });
    }

    page.append(&card);

    let note = gtk4::Label::new(Some(&gettext(
        "Changes apply system-wide after the next login. Locale \
         writes require admin authentication.",
    )));
    note.add_css_class("dim-label");
    note.set_xalign(0.0);
    note.set_wrap(true);
    page.append(&note);

    page.upcast()
}

/// Extract a `KEY=value` token or "Key: value" line from status text.
fn extract(status: &str, key: &str) -> Option<String> {
    for line in status.lines() {
        if let Some(pos) = line.find(key) {
            // "Key: value" lines carry a space after the colon —
            // trim both ends or the first whitespace search lands
            // on position zero and the value is silently dropped.
            let rest = line[pos + key.len()..].trim();
            // Stop at the next key separator for inline lists.
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let v = rest[..end].trim().to_string();
            if !v.is_empty() && v != "(unset)" {
                return Some(v);
            }
        }
    }
    None
}

/// Boxed-list row with a locale dropdown → SetLocale via locale1.
fn locale_row(
    title: &str,
    sub: &str,
    cur: &str,
    locales: &[String],
    keys: &str,
) -> gtk4::ListBoxRow {
    let dd = gtk4::DropDown::from_strings(&locales.iter().map(String::as_str).collect::<Vec<_>>());
    if let Some(i) = locales.iter().position(|l| l == cur) {
        dd.set_selected(i as u32);
    }
    dd.set_valign(gtk4::Align::Center);
    let (ls, ks) = (locales.to_vec(), keys.to_string());
    dd.connect_selected_notify(move |d| {
        let Some(loc) = ls.get(d.selected() as usize) else {
            return;
        };
        // Build KEY=locale args for each locale category.
        let args: Vec<String> = ks.split('|').map(|k| format!("{k}={loc}")).collect();
        set_locale(&args);
    });
    row_widget(title, sub, dd.upcast())
}



/// System keyboard configuration (layout, model, variant) read from
/// /etc/default/keyboard — the file console-setup generates the
/// text-console keymap from at boot. This is the real state; localed's
/// "VC Keymap" reads the upstream KEYMAP= format Debian does not use.
fn keyboard_conf() -> (String, String, String) {
    let contents = std::fs::read_to_string("/etc/default/keyboard").unwrap_or_default();
    let (mut layout, mut model, mut variant) = (String::new(), "pc105".to_string(), String::new());
    for line in contents.lines() {
        if let Some(v) = line.strip_prefix("XKBLAYOUT=") {
            layout = v.trim_matches('"').to_string();
        } else if let Some(v) = line.strip_prefix("XKBMODEL=") {
            model = v.trim_matches('"').to_string();
        } else if let Some(v) = line.strip_prefix("XKBVARIANT=") {
            variant = v.trim_matches('"').to_string();
        }
    }
    (layout, model, variant)
}

/// Dropdown row for the system-wide keyboard layout. Writes through
/// localed's SetX11Keyboard with convert=true — the canonical,
/// polkit-authorised path that updates both the system default and
/// the console keymap derivation in one step.
fn keymap_row() -> gtk4::ListBoxRow {
    let (cur, model, variant) = keyboard_conf();
    let layouts = crate::panels::common::xkb_layouts();
    let labels: Vec<String> = layouts
        .iter()
        .map(|(code, desc)| {
            if desc.is_empty() {
                code.clone()
            } else {
                format!("{desc} ({code})")
            }
        })
        .collect();
    let dd = gtk4::DropDown::from_strings(&labels.iter().map(String::as_str).collect::<Vec<_>>());
    dd.set_enable_search(true);
    dd.set_valign(gtk4::Align::Center);
    if let Some(i) = layouts.iter().position(|(code, _)| *code == cur) {
        dd.set_selected(i as u32);
    }
    let codes: Vec<String> = layouts.iter().map(|(c, _)| c.clone()).collect();
    dd.connect_selected_notify(move |d| {
        let Some(code) = codes.get(d.selected() as usize) else {
            return;
        };
        if *code == cur {
            return;
        }
        let _ = Command::new("gdbus")
            .args([
                "call",
                "--system",
                "--dest",
                BUS,
                "--object-path",
                OBJ,
                "--method",
                "org.freedesktop.locale1.SetX11Keyboard",
                code,
                &model,
                &variant,
                "",
                "true", // convert — update the console keymap too
                "true", // interactive — allow polkit auth prompt
            ])
            .output();
    });
    row_widget(
        &gettext("Console keymap"),
        &gettext("System-wide keyboard layout — the text console keymap is generated from it"),
        dd.upcast(),
    )
}

/// Activatable row showing a dimmed value and a forward chevron —
/// clicking it jumps to the panel that owns the setting.
fn jump_row(title: &str, value: &str) -> gtk4::ListBoxRow {
    let trailing = Box::new(Orientation::Horizontal, 6);
    trailing.set_valign(gtk4::Align::Center);
    let l = gtk4::Label::new(Some(value));
    l.add_css_class("dim-label");
    let chevron = gtk4::Image::from_icon_name("go-next-symbolic");
    trailing.append(&l);
    trailing.append(&chevron);
    let row = row_widget(title, "", trailing.upcast());
    row.set_activatable(true);
    row
}

/// Generic row: title+subtitle left, control right.
fn row_widget(title: &str, sub: &str, control: gtk4::Widget) -> gtk4::ListBoxRow {
    let inner = Box::new(Orientation::Horizontal, 12);
    for m in ["top", "bottom", "start", "end"] {
        inner.set_property(&format!("margin-{m}"), 12);
    }
    let texts = Box::new(Orientation::Vertical, 2);
    texts.set_hexpand(true);
    texts.set_valign(gtk4::Align::Center);
    let t = gtk4::Label::new(Some(title));
    t.set_xalign(0.0);
    texts.append(&t);
    if !sub.is_empty() {
        let s = gtk4::Label::new(Some(sub));
        s.add_css_class("dim-label");
        s.add_css_class("caption");
        s.set_xalign(0.0);
        texts.append(&s);
    }
    inner.append(&texts);
    inner.append(&control);
    let r = gtk4::ListBoxRow::new();
    r.set_child(Some(&inner));
    r
}

/// Write locale via org.freedesktop.locale1.SetLocale — varargs of
/// KEY=val strings plus the interactive flag (polkit prompt).
fn set_locale(assignments: &[String]) {
    let mut c = Command::new("gdbus");
    c.args([
        "call",
        "--system",
        "--dest",
        BUS,
        "--object-path",
        OBJ,
        "--method",
        "org.freedesktop.locale1.SetLocale",
    ]);
    for a in assignments {
        c.arg(a);
    }
    c.arg("true"); // interactive — allow polkit auth prompt
    let _ = c.output();
}
