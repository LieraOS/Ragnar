// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — compositor panel: per-monitor layout mode
// Copyright (C) 2026 LieraOS Project
//
// Odin's layout policies (floating | tiling | spatial) as a
// dropdown per live output plus the default baseline — wired
// over the org.liera.Odin.Settings D-Bus channel and applied on
// the compositor's next frame tick. Under labwc the rows sit
// locked: rc.xml has no per-monitor layout concept.

use super::odin;
use super::widgets::locked_row;
use crate::backend::compositor::{supports, Cap};
use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;

/// Wire name → display label for the policies Odin ships;
/// unknown future names pass through untranslated.
fn label_for(policy: &str) -> String {
    match policy {
        "floating" => gettext("Floating"),
        "tiling" => gettext("Tiling"),
        "spatial" => gettext("Spatial (3D)"),
        other => other.to_string(),
    }
}

/// One policy dropdown bound to a D-Bus setter. `selected` is
/// the current wire name; `apply` fires on every user pick.
fn policy_dropdown(
    policies: &[String],
    selected: &str,
    apply: impl Fn(&str) + 'static,
) -> gtk4::DropDown {
    let labels: Vec<String> = policies.iter().map(|p| label_for(p)).collect();
    let dd = gtk4::DropDown::from_strings(&labels.iter().map(String::as_str).collect::<Vec<_>>());
    // Selected first, handler second — picking the startup value
    // must not bounce a write back to the compositor.
    dd.set_selected(policies.iter().position(|p| p == selected).unwrap_or(0) as u32);
    dd.set_valign(gtk4::Align::Center);
    let ids: Vec<String> = policies.to_vec();
    dd.connect_selected_notify(move |d| {
        if let Some(id) = ids.get(d.selected() as usize) {
            apply(id);
        }
    });
    dd
}

/// The "Layout mode" section — live per-monitor dropdowns under
/// Odin, a locked row under foreign compositors.
pub fn section() -> gtk4::Box {
    let b = common::section(&gettext("Layout mode"));
    let card = common::card();

    if !supports(Cap::Layouts) {
        locked_row(&card, &gettext("Per-monitor layout mode"), Cap::Layouts);
        b.append(&card);
        b.append(&common::note(&gettext(
            "Window layout modes are an Odin feature — labwc \
             always runs floating.",
        )));
        return b;
    }

    let policies = odin::fetch_policies();
    if policies.is_empty() {
        locked_row(&card, &gettext("Per-monitor layout mode"), Cap::Layouts);
        b.append(&card);
        b.append(&common::note(&gettext(
            "Odin's settings channel did not answer — the \
             compositor may be running nested or an older build.",
        )));
        return b;
    }

    // Baseline — applies to every monitor without its own pick.
    let dd = policy_dropdown(&policies, &odin::fetch_default(), |p| {
        odin::send_default(p);
    });
    card.append(&common::row(
        &gettext("Default layout"),
        &gettext("Applies to every monitor without its own setting."),
        dd.upcast(),
    ));

    // One dropdown per live output — the connector name (DP-3,
    // HDMI-A-1…) is the row title, matching the display panel.
    for (name, policy) in odin::fetch_outputs() {
        let out = name.clone();
        let dd = policy_dropdown(&policies, &policy, move |p| {
            odin::send_policy(&out, p);
        });
        card.append(&common::row(&name, "", dd.upcast()));
    }

    b.append(&card);
    b.append(&common::note(&gettext(
        "Layouts apply instantly and per monitor — switching a \
         monitor to spatial replaces its window view with the 3D \
         scene. Windows keep running underneath.",
    )));
    b
}
