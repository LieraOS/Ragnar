// Copyright (C) Jörg Schröder
//! Row rendering for the Wi-Fi section: the scan/disconnect action
//! rows live in `mod.rs`'s `render`, everything about individual
//! network rows — signal icons, subtitles, the connect activation
//! and the right-click menu — lives here.

use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use adw::{prelude::*, ActionRow};
use gtk4::Image;
use libadwaita as adw;

use crate::backend::{self, WifiNetwork};

use super::{connect, render, Section, POLL_MS};

/// Add a widget to the group and track it as rendered state.
pub(super) fn push_row(ui: &Rc<Section>, widget: &gtk4::Widget) {
    ui.group.add(widget);
    ui.rows.borrow_mut().push(widget.clone());
}

/// One network row: signal icon, SSID, band + security, and the
/// click target for the connect flow. The currently connected
/// network is not clickable — disconnecting happens only through the
/// dedicated Disconnect row.
pub(super) fn network_row(ui: &Rc<Section>, net: &WifiNetwork) -> ActionRow {
    let clickable = ui.connecting.borrow().is_none()
        && ui.connected.borrow().as_deref() != Some(net.ssid.as_str());
    let row = ActionRow::builder()
        .title(&net.ssid)
        .subtitle(subtitle(ui, net))
        .activatable(clickable)
        .build();
    row.add_prefix(&Image::from_icon_name(signal_icon(net.signal_dbm)));

    if ui.connected.borrow().as_deref() == Some(net.ssid.as_str()) {
        row.add_suffix(&Image::from_icon_name("emblem-ok-symbolic"));
    } else if net.secured {
        row.add_suffix(&Image::from_icon_name("channel-secure-symbolic"));
    }

    // Stored profiles get a forget button — dropping stale hotel
    // or café networks should not require a terminal.
    if backend::wifi_is_known(&net.ssid) {
        let forget_btn = gtk4::Button::builder()
            .icon_name("user-trash-symbolic")
            .valign(gtk4::Align::Center)
            .tooltip_text(gettextrs::gettext("Forget saved network"))
            .build();
        forget_btn.add_css_class("flat");
        {
            let ssid = net.ssid.clone();
            let ui2 = Rc::clone(ui);
            forget_btn.connect_clicked(move |_| {
                let ssid = ssid.clone();
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(backend::wifi_forget(&ssid));
                });
                let ui3 = Rc::clone(&ui2);
                gtk4::glib::timeout_add_local(Duration::from_millis(POLL_MS), move || {
                    match rx.try_recv() {
                        Ok(result) => {
                            if let Err(err) = result {
                                tracing::warn!("forget failed: {err:#}");
                            }
                            // Re-render so the button disappears.
                            render(&ui3);
                            gtk4::glib::ControlFlow::Break
                        }
                        Err(mpsc::TryRecvError::Empty) => gtk4::glib::ControlFlow::Continue,
                        Err(mpsc::TryRecvError::Disconnected) => gtk4::glib::ControlFlow::Break,
                    }
                });
            });
        }
        row.add_suffix(&forget_btn);
    }

    if clickable {
        let ui2 = Rc::clone(ui);
        let net = net.clone();
        row.connect_activated(move |_| connect::begin_connect(Rc::clone(&ui2), net.clone()));
    }

    // Right-click context menu — Connect/Disconnect, Properties,
    // Forget. The full iwd profile editor lives in `properties`.
    {
        let pop = gtk4::Popover::new();
        pop.set_parent(&row);
        pop.set_has_arrow(false);
        let pbox = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        pbox.set_margin_top(6);
        pbox.set_margin_bottom(6);
        pbox.set_margin_start(6);
        pbox.set_margin_end(6);
        let is_conn = ui.connected.borrow().as_deref() == Some(net.ssid.as_str());
        let conn_btn = gtk4::Button::with_label(&gettextrs::gettext(if is_conn {
            "Disconnect"
        } else {
            "Connect"
        }));
        conn_btn.set_has_frame(false);
        {
            let (u, n, p) = (ui.clone(), net.clone(), pop.clone());
            conn_btn.connect_clicked(move |_| {
                p.popdown();
                if is_conn {
                    connect::start_disconnect(u.clone());
                } else {
                    connect::begin_connect(u.clone(), n.clone());
                }
            });
        }
        pbox.append(&conn_btn);
        let props_btn = gtk4::Button::with_label(&gettextrs::gettext("Properties…"));
        props_btn.set_has_frame(false);
        {
            let (u, n, p) = (ui.clone(), net.clone(), pop.clone());
            props_btn.connect_clicked(move |_| {
                p.popdown();
                crate::ui::wifi::properties::present(&u, n.ssid.clone());
            });
        }
        pbox.append(&props_btn);
        pop.set_child(Some(&pbox));
        let click = gtk4::GestureClick::new();
        click.set_button(3);
        let p = pop.clone();
        click.connect_pressed(move |g, _, x, y| {
            p.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            p.popup();
            g.set_state(gtk4::EventSequenceState::Claimed);
        });
        row.add_controller(click);
    }
    row
}

/// `"72 % · 5 GHz · Secured"` from dBm and frequency; the connected
/// network is marked accordingly.
fn subtitle(ui: &Rc<Section>, net: &WifiNetwork) -> String {
    // The band is shown only when the frequency is actually known —
    // production iwd builds expose no per-network frequency, and a
    // guessed "2.4 GHz" label is worse than none.
    let band = match net.frequency_mhz {
        f if f > 3000 => Some("5 GHz"),
        f if f > 0 => Some("2.4 GHz"),
        _ => None,
    };
    let secured = if net.secured {
        gettextrs::gettext("Secured")
    } else {
        gettextrs::gettext("Open")
    };
    let mut parts: Vec<String> = vec![format!("{} %", signal_percent(net.signal_dbm))];
    if let Some(band) = band {
        parts.push(band.to_string());
    }
    parts.push(secured);
    let text = parts.join(" · ");
    if ui.connected.borrow().as_deref() == Some(net.ssid.as_str()) {
        format!("{} · {text}", gettextrs::gettext("Connected"))
    } else {
        text
    }
}

/// Rough dBm → percentage mapping used for display only.
fn signal_percent(dbm: i16) -> i16 {
    (2 * (dbm + 100)).clamp(0, 100)
}

/// Signal-strength icon name per dBm bucket.
fn signal_icon(dbm: i16) -> &'static str {
    if dbm >= -50 {
        "network-wireless-signal-excellent-symbolic"
    } else if dbm >= -60 {
        "network-wireless-signal-good-symbolic"
    } else if dbm >= -70 {
        "network-wireless-signal-ok-symbolic"
    } else {
        "network-wireless-signal-weak-symbolic"
    }
}
