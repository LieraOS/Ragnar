// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — compositor panel: layout & behaviour
// Copyright (C) 2026 LieraOS Project
//
// The `<core>`, `<margins>`, `<desktops>`, `<focus>`, `<snapping>`,
// `<placement>` and `<windowSwitcher>` blocks: window gaps, work-area
// margins, focus behaviour, snap distances, new-window
// placement, tearing and the Alt-Tab switcher.

use super::widgets::{attr_spin_row, attr_switch_row, choice_row, spin_row, switch_row};
use crate::i18n::msgid;
use crate::panels::common;
use gettextrs::gettext;
use gtk4::prelude::*;

/// Focus-follows-mouse choices — const so the msgid markers promote.
const FOLLOW_OPTS: &[(&str, &str)] = &[("no", msgid("Off")), ("yes", msgid("On"))];

/// labwc placement policies.
const PLACEMENT_OPTS: &[(&str, &str)] = &[
    ("center", msgid("Center")),
    ("cursor", msgid("Under the cursor")),
    ("automatic", msgid("Automatic")),
    ("cascade", msgid("Cascade")),
];

/// The layout/behaviour cards.
pub fn section() -> gtk4::Box {
    let b = common::section(&gettext("Layout & behaviour"));

    // -- Gaps & work area --------------------------------------------
    let card = common::card();
    spin_row(
        &card,
        &gettext("Window gap"),
        &gettext("Space kept between tiled windows, in pixels."),
        "core",
        "gap",
        (0.0, 100.0),
        0.0,
    );
    attr_spin_row(
        &card,
        &gettext("Work-area margin: top"),
        &gettext("Pixels reserved at the top edge (e.g. for a dock)."),
        "margin",
        "top",
        (0.0, 200.0),
        0.0,
    );
    attr_spin_row(
        &card,
        &gettext("Work-area margin: bottom"),
        &gettext("Pixels reserved at the bottom edge."),
        "margin",
        "bottom",
        (0.0, 200.0),
        0.0,
    );
    attr_spin_row(
        &card,
        &gettext("Work-area margin: left"),
        &gettext("Pixels reserved at the left edge."),
        "margin",
        "left",
        (0.0, 200.0),
        0.0,
    );
    attr_spin_row(
        &card,
        &gettext("Work-area margin: right"),
        &gettext("Pixels reserved at the right edge."),
        "margin",
        "right",
        (0.0, 200.0),
        0.0,
    );
    b.append(&card);
    b.append(&common::note(&gettext(
        "Margins shrink the usable screen area — windows and panels \
         respect them when tiling or maximizing.",
    )));

    // -- Focus ----------------------------------------------------------
    let card = common::card();
    choice_row(
        &card,
        &gettext("Focus follows mouse"),
        &gettext("Focus the window under the pointer without clicking."),
        "focus",
        "followMouse",
        FOLLOW_OPTS,
        "no",
    );
    switch_row(
        &card,
        &gettext("Raise on focus"),
        &gettext("Bring the focused window to the front."),
        "focus",
        "raiseOnFocus",
        false,
    );
    spin_row(
        &card,
        &gettext("Raise delay"),
        &gettext("Milliseconds before a focused window is raised."),
        "focus",
        "raiseOnFocusDelay",
        (0.0, 3000.0),
        500.0,
    );
    b.append(&card);

    // -- Snapping & placement -------------------------------------------
    let card = common::card();
    attr_spin_row(
        &card,
        &gettext("Snap distance: windows"),
        &gettext("Pixels before a dragged window snaps to another window."),
        "range",
        "inner",
        (0.0, 50.0),
        10.0,
    );
    attr_spin_row(
        &card,
        &gettext("Snap distance: screen edges"),
        &gettext("Pixels before a dragged window snaps to a screen edge."),
        "range",
        "outer",
        (0.0, 50.0),
        10.0,
    );
    switch_row(
        &card,
        &gettext("Top edge maximizes"),
        &gettext("Dragging a window to the top edge maximizes it."),
        "snapping",
        "topMaximize",
        true,
    );
    choice_row(
        &card,
        &gettext("New window placement"),
        &gettext("Where new windows appear on screen."),
        "placement",
        "policy",
        PLACEMENT_OPTS,
        "center",
    );
    switch_row(
        &card,
        &gettext("Allow tearing"),
        &gettext("Fullscreen applications may bypass vsync for lower latency."),
        "core",
        "allowTearing",
        false,
    );
    b.append(&card);

    // -- Window switcher (Alt-Tab) --------------------------------------
    // labwc carries these as attributes on <windowSwitcher>; the
    // defaults follow rc.xml.all so untouched systems behave upstream.
    let card = common::card();
    attr_switch_row(
        &card,
        &gettext("Live previews"),
        &gettext("Show a thumbnail of each window while switching."),
        "windowSwitcher",
        "preview",
        true,
    );
    attr_switch_row(
        &card,
        &gettext("Highlight outlines"),
        &gettext("Draw an outline around the window that would be focused."),
        "windowSwitcher",
        "outlines",
        true,
    );
    attr_switch_row(
        &card,
        &gettext("Unshade while switching"),
        &gettext("Roll shaded windows down when they are selected."),
        "windowSwitcher",
        "unshade",
        true,
    );
    super::widgets::osd_style_row(&card);
    b.append(&card);
    b.append(&common::note(&gettext(
        "These shape the window switcher reached with Alt-Tab.",
    )));

    b
}
