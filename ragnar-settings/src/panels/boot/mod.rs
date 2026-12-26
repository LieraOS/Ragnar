// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — "Boot & kernel" panel (advanced)
// Copyright (C) 2026 LieraOS Project
//
// Boot truth: which kernel runs, with which parameters, which are
// installed — plus the two GRUB settings a user legitimately tunes
// (menu timeout, default entry). Boot entries are read from the real
// grub.cfg once through pkexec because the file is root-only; the
// default is written back as the entry TITLE, not an index, so the
// choice survives kernel installations reordering the menu. Writes
// go to /etc/default/grub via pkexec and are activated with
// update-grub. This panel is advanced because a wrong default entry
// can strand a boot.

use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;
use std::process::Command;

/// grub-mkconfig drop-in, standard on Debian-family systems.
const GRUB_CONF: &str = "/etc/default/grub";

/// One top-level boot menu entry, exactly as GRUB shows it.
#[derive(Debug, Clone)]
struct BootEntry {
    /// Menu title between the quotes of the menuentry line.
    title: String,
}

/// Read a KEY=value pair from /etc/default/grub.
fn grub_key(key: &str) -> Option<String> {
    let contents = std::fs::read_to_string(GRUB_CONF).ok()?;
    for line in contents.lines() {
        if let Some(v) = line.trim().strip_prefix(&format!("{key}=")) {
            return Some(v.trim_matches('"').to_string());
        }
    }
    None
}

/// Installed kernel versions, newest first, from /boot/vmlinuz-*.
fn installed_kernels() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir("/boot")
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .strip_prefix("vmlinuz-")
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v.dedup();
    v
}

/// Top-level menuentries of the generated grub.cfg. The file is
/// root-only, so the read goes through pkexec once — one prompt,
/// full truth, no cached copies of boot internals lying around.
fn boot_entries() -> Vec<BootEntry> {
    let script = "grep -n '^menuentry' /boot/grub/grub.cfg";
    let out = Command::new("pkexec").args(["sh", "-c", script]).output();
    let Ok(out) = out else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    parse_entries(&text)
}

/// Parse grep -n output into the bootable defaults. grub-mkconfig
/// indents submenu members with a tab, so only column-0 `menuentry`
/// lines survive the grep — every line we see IS a top-level entry.
fn parse_entries(grep_out: &str) -> Vec<BootEntry> {
    grep_out
        .lines()
        .filter_map(|line| {
            let body = line.split_once(':').map(|x| x.1).unwrap_or("");
            extract_title(body)
        })
        .map(|title| BootEntry { title })
        .collect()
}

/// Title text between the first pair of single or double quotes.
fn extract_title(menuentry_line: &str) -> Option<String> {
    let q = if menuentry_line.contains('\'') {
        '\''
    } else {
        '"'
    };
    let mut parts = menuentry_line.splitn(3, q);
    parts.next()?;
    parts.next().map(str::to_string)
}

/// Write a grub key through pkexec and regenerate the real config.
fn write_grub(key: &str, value: &str) {
    let script = format!(
        "if grep -q '^{key}=' {conf}; then \
           sed -i 's|^{key}=.*|{key}=\"{value}\"|' {conf}; \
         else \
           echo '{key}=\"{value}\"' >> {conf}; \
         fi && update-grub",
        key = key,
        value = value.replace('"', ""),
        conf = GRUB_CONF
    );
    let _ = Command::new("pkexec").args(["sh", "-c", &script]).status();
}

/// Build the panel.
pub fn build() -> gtk4::Widget {
    let page = common::page(&gettext("Boot and kernel"));

    // -- Current state (read-only truth) -------------------------------------
    let sec = common::section(&gettext("Running system"));
    let card = common::card();
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| gettext("Unknown").to_string());
    card.append(&info_row(&gettext("Running kernel"), &kernel));
    let cmdline = std::fs::read_to_string("/proc/cmdline")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    card.append(&info_row(&gettext("Boot parameters"), &cmdline));
    let kernels = installed_kernels();
    if kernels.len() > 1 {
        card.append(&info_row(
            &gettext("Installed kernels"),
            &kernels.join(", "),
        ));
    }
    sec.append(&card);
    page.append(&sec);

    // -- Boot menu ------------------------------------------------------------
    let sec = common::section(&gettext("Boot menu"));
    let card = common::card();

    // Entries load lazily: opening the panel costs nothing, the
    // privileged read happens only when the user explicitly asks —
    // same unlock-button contract GNOME uses for system settings.
    let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    let load_btn = gtk4::Button::with_label(&gettext("Load entries…"));
    load_btn.set_valign(gtk4::Align::Center);
    let entry_row = common::row(
        &gettext("Default entry"),
        &gettext("Loading the boot menu entries requires administrator confirmation."),
        load_btn.clone().upcast(),
    );
    card.append(&entry_row);
    row_box.append(&entry_row);
    {
        let card_weak = card.downgrade();
        let entry_row_weak = entry_row.downgrade();
        load_btn.connect_clicked(move |btn| {
            let entries = boot_entries();
            let (Some(card), Some(entry_row)) = (card_weak.upgrade(), entry_row_weak.upgrade())
            else {
                return;
            };
            card.remove(&entry_row);
            if entries.is_empty() {
                // Confirmation declined or no menu parseable — say so
                // instead of pretending an empty system.
                let r = common::row(
                    &gettext("Default entry"),
                    &gettext("Boot entries unreadable — confirmation declined or no menu found."),
                    gtk4::Label::new(None).upcast(),
                );
                r.set_sensitive(false);
                card.prepend(&r);
                return;
            }
            let cur_default = grub_key("GRUB_DEFAULT").unwrap_or_else(|| "0".into());
            let names: Vec<&str> = entries.iter().map(|e| e.title.as_str()).collect();
            let drop = gtk4::DropDown::from_strings(&names);
            if let Some(pos) = entries.iter().position(|e| e.title == cur_default) {
                drop.set_selected(pos as u32);
            } else if cur_default == "0" {
                drop.set_selected(0);
            }
            let entries_for_write = entries.clone();
            drop.connect_selected_notify(move |d| {
                let idx = d.selected() as usize;
                if let Some(e) = entries_for_write.get(idx) {
                    write_grub("GRUB_DEFAULT", &e.title);
                }
            });
            let r = common::row(
                &gettext("Default entry"),
                &gettext("Entry booted when nothing is chosen in the menu."),
                drop.upcast(),
            );
            card.prepend(&r);
            btn.set_visible(false);
        });
    }

    // Menu timeout in seconds.
    let adj = gtk4::Adjustment::new(5.0, 0.0, 60.0, 1.0, 5.0, 0.0);
    if let Some(t) = grub_key("GRUB_TIMEOUT").and_then(|v| v.parse::<f64>().ok()) {
        adj.set_value(t);
    }
    let spin = gtk4::SpinButton::new(Some(&adj), 1.0, 0);
    spin.connect_value_changed(|s| {
        write_grub("GRUB_TIMEOUT", &(s.value() as u32).to_string());
    });
    card.append(&common::row(
        &gettext("Menu timeout"),
        &gettext("Seconds the boot menu waits before the default starts."),
        spin.upcast(),
    ));
    sec.append(&card);
    page.append(&sec);

    page.append(&common::note(&gettext(
        "Changes rewrite the boot configuration and apply from the \
         next boot — administrator confirmation is required. A wrong \
         default entry can make the system unbootable.",
    )));
    page.upcast()
}

/// Read-only info row.
fn info_row(label: &str, value: &str) -> gtk4::ListBoxRow {
    let v = gtk4::Label::new(Some(value));
    v.set_valign(gtk4::Align::Center);
    v.add_css_class("dim-label");
    v.set_wrap(true);
    v.set_max_width_chars(48);
    v.set_xalign(1.0);
    common::row(label, "", v.upcast())
}
