// Copyright (C) Jörg Schröder
//! Wi-Fi section embedded in the Interfaces page: a persistent
//! "Wi-Fi Networks" preferences group that hosts the whole
//! scan → connect workflow. The scan action stays on top, results
//! render below it; secured networks ask for a password, everything
//! is persisted by iwd itself in `/var/lib/iwd`.

mod connect;
mod properties;
mod rows;
mod tasks;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use libadwaita as adw;

use adw::prelude::*;
use adw::{ActionRow, PreferencesGroup, Spinner};
use gtk4::Image;

use crate::backend::{self, LinkKind, WifiNetwork};
use rows::{network_row, push_row};

/// Poll interval for worker results arriving on the main loop.
const POLL_MS: u64 = 200;

/// How often the connected state is re-read from iwd — a single
/// `Station.ConnectedNetwork` property fetch. Read-only: it can
/// never drop or alter the association.
const STATUS_SECS: u64 = 4;

/// Shared section state. All fields are interior-mutable because the
/// group outlives every closure that mutates it.
struct Section {
    group: PreferencesGroup,
    iface: String,
    /// Widgets belonging to the current render pass.
    rows: RefCell<Vec<gtk4::Widget>>,
    /// Networks from the last completed scan.
    nets: RefCell<Vec<WifiNetwork>>,
    scanning: Cell<bool>,
    /// SSID currently being connected to, if any.
    connecting: RefCell<Option<String>>,
    /// SSID that is connected right now, if any — synced live from
    /// iwd, not just from our own connect requests.
    connected: RefCell<Option<String>>,
    /// Transient error/info banner shown under the scan row.
    notice: RefCell<Option<String>>,
    /// Guard distinguishing user flips of the radio switch from the
    /// programmatic re-sync after a toggle — without it the re-sync
    /// would retrigger the handler in a loop.
    power_sync: Cell<bool>,
}

/// Build the Wi-Fi section for the first wireless adapter, if any.
/// Returns `None` on machines without wireless hardware so the
/// Interfaces page simply omits the group.
pub fn section() -> Option<PreferencesGroup> {
    let iface = wifi_iface()?;
    let group = PreferencesGroup::builder()
        .title(gettextrs::gettext("Wi-Fi Networks"))
        .description(format!(
            "{} · {}",
            iface,
            gettextrs::gettext("Select a network to connect.")
        ))
        .build();

    let ui = Rc::new(Section {
        group: group.clone(),
        iface,
        rows: RefCell::new(Vec::new()),
        nets: RefCell::new(Vec::new()),
        scanning: Cell::new(false),
        connecting: RefCell::new(None),
        connected: RefCell::new(None),
        notice: RefCell::new(None),
        power_sync: Cell::new(false),
    });
    // Radio power switch stays pinned at the top of the group — it
    // is not part of the re-rendered row set, so it survives every
    // scan cycle. Bound to the rfkill soft-block state.
    let power = adw::SwitchRow::builder()
        .title(gettextrs::gettext("Wi-Fi radio"))
        .subtitle(gettextrs::gettext("Switches the wireless card on or off."))
        .active(!backend::wlan_soft_blocked() && !backend::wlan_hard_blocked())
        .build();
    {
        let power = power.clone();
        let ui_toggle = Rc::clone(&ui);
        power.connect_active_notify(move |sw| {
            // Programmatic re-syncs flip the switch as well — those
            // carry no user intent and must not retrigger the toggle.
            if ui_toggle.power_sync.get() {
                return;
            }
            let want_blocked = !sw.is_active();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let op = backend::set_wlan_blocked(want_blocked);
                // Re-read the truth afterwards: a hard-blocked radio
                // ignores the soft unblock even when the command
                // itself exits successfully — the kernel owns those.
                let soft = backend::wlan_soft_blocked();
                let hard = backend::wlan_hard_blocked();
                let _ = tx.send((op, soft, hard, want_blocked));
            });
            let ui_poll = Rc::clone(&ui_toggle);
            let sw = sw.clone();
            gtk4::glib::timeout_add_local(Duration::from_millis(POLL_MS), move || {
                match rx.try_recv() {
                    Ok((op, soft, hard, want_blocked)) => {
                        // Sync the switch back to reality, guarding
                        // against recursion into this very handler.
                        ui_poll.power_sync.set(true);
                        sw.set_active(!soft && !hard);
                        ui_poll.power_sync.set(false);
                        if let Err(err) = &op {
                            tracing::warn!("rfkill toggle failed: {err:#}");
                            *ui_poll.notice.borrow_mut() = Some(format!(
                                "{}: {err:#}",
                                gettextrs::gettext("Could not switch the radio")
                            ));
                        } else if !want_blocked && (soft || hard) {
                            // The user asked for ON but the radio is
                            // still blocked — the reason decides the
                            // message.
                            *ui_poll.notice.borrow_mut() = Some(if hard {
                                gettextrs::gettext(
                                    "The radio is switched off by a hardware switch or key — software cannot turn it on.",
                                )
                            } else {
                                gettextrs::gettext(
                                    "The radio stayed off — the unblock was not applied.",
                                )
                            });
                        }
                        // Power-state coupling: a switched-off radio
                        // invalidates every scan result ever shown —
                        // the list must empty rather than keep lying
                        // about nearby networks. A switched-on radio
                        // starts discovery fresh, so the list rebuilds
                        // from live scans instead of stale memory.
                        if op.is_ok() {
                            if want_blocked {
                                ui_poll.nets.borrow_mut().clear();
                            } else if !soft && !hard {
                                tasks::start_scan(Rc::clone(&ui_poll));
                            }
                        }
                        render(&ui_poll);
                        gtk4::glib::ControlFlow::Break
                    }
                    Err(mpsc::TryRecvError::Empty) => gtk4::glib::ControlFlow::Continue,
                    Err(mpsc::TryRecvError::Disconnected) => gtk4::glib::ControlFlow::Break,
                }
            });
        });
    }
    group.add(&power);

    // Scan right away — users expect nearby networks to appear
    // without pressing a button, like every other network UI does.
    tasks::start_scan(Rc::clone(&ui));
    // Reflect the live association — an iwd autoconnect or a later
    // drop shows correctly instead of a stale manual flag.
    tasks::sync_connected(Rc::clone(&ui));

    // Periodic live-state sync (read-only). Stops once the page is
    // gone — the WeakRef fails to upgrade.
    let weak = group.downgrade();
    let ui_timer = Rc::clone(&ui);
    gtk4::glib::timeout_add_local(Duration::from_secs(STATUS_SECS), move || {
        if weak.upgrade().is_none() {
            return gtk4::glib::ControlFlow::Break;
        }
        tasks::sync_connected(Rc::clone(&ui_timer));
        gtk4::glib::ControlFlow::Continue
    });

    Some(group)
}

/// First wireless interface name, if the machine has one.
fn wifi_iface() -> Option<String> {
    backend::collect_interfaces()
        .ok()?
        .into_iter()
        .find(|i| i.kind == LinkKind::Wifi)
        .map(|i| i.name)
}

/// Rebuild the section rows from the current state.
fn render(ui: &Rc<Section>) {
    for row in ui.rows.borrow_mut().drain(..) {
        ui.group.remove(&row);
    }

    let busy = ui.scanning.get() || ui.connecting.borrow().is_some();

    // The scan action stays on top so it is always reachable, no
    // matter how long the result list below grows.
    let scan_row = ActionRow::builder()
        .title(if ui.nets.borrow().is_empty() {
            gettextrs::gettext("Scan for Networks")
        } else {
            gettextrs::gettext("Scan again")
        })
        .activatable(!busy)
        .build();
    scan_row.add_prefix(&Image::from_icon_name("view-refresh-symbolic"));
    if !busy {
        let ui2 = Rc::clone(ui);
        scan_row.connect_activated(move |_| tasks::start_scan(Rc::clone(&ui2)));
    }
    push_row(ui, &scan_row.upcast());

    if ui.scanning.get() {
        let row = ActionRow::builder()
            .title(gettextrs::gettext("Scanning…"))
            .build();
        row.add_suffix(&Spinner::new());
        push_row(ui, &row.upcast());
    }

    if let Some(ssid) = ui.connecting.borrow().clone() {
        let row = ActionRow::builder()
            .title(format!("{} {ssid}…", gettextrs::gettext("Connecting to")))
            .build();
        row.add_suffix(&Spinner::new());
        push_row(ui, &row.upcast());
    }

    if let Some(msg) = ui.notice.borrow().clone() {
        let row = ActionRow::builder().subtitle(msg).build();
        row.add_prefix(&Image::from_icon_name("dialog-warning-symbolic"));
        push_row(ui, &row.upcast());
    }

    // The connected network always pins to the top of the list —
    // it is the one the user most likely wants to act on.
    let connected_ssid = ui.connected.borrow().clone();
    let nets = ui.nets.borrow();
    let mut ordered: Vec<&crate::backend::WifiNetwork> = Vec::new();
    if let Some(ssid) = &connected_ssid {
        ordered.extend(nets.iter().filter(|n| &n.ssid == ssid));
    }
    ordered.extend(
        nets.iter()
            .filter(|n| Some(&n.ssid) != connected_ssid.as_ref()),
    );
    for net in ordered {
        push_row(ui, &network_row(ui, net).upcast());
    }

    // A dedicated disconnect action while associated — the link only
    // goes down on an explicit user request, never implicitly.
    if let Some(ssid) = ui.connected.borrow().clone() {
        let row = ActionRow::builder()
            .title(format!(
                "{} “{ssid}”",
                gettextrs::gettext("Disconnect from")
            ))
            .activatable(true)
            .build();
        row.add_prefix(&Image::from_icon_name("media-playback-stop-symbolic"));
        let ui2 = Rc::clone(ui);
        row.connect_activated(move |_| connect::start_disconnect(Rc::clone(&ui2)));
        push_row(ui, &row.upcast());
    }
}
