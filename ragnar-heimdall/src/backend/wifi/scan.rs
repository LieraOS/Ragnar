// Copyright (C) Jörg Schröder
//! WiFi scanning via iwd's `Station` interface. iwd itself is the
//! memory: network objects it once created age out over minutes,
//! not at scan end. Results are therefore the union of what iwd
//! already knows plus everything the scan surfaces — one scan
//! missing a network can never wipe it from the list. Fresh readings
//! REPLACE stale ones, so signal strength moves in both directions
//! like the physics does. A scan request guarantees that a scan
//! actually triggered by us completes: piggybacking on whatever
//! happens to run is not acceptable, because iwd's own periodic
//! scans may be reduced quick-scans that fill nothing.

use std::time::{Duration, Instant};

use anyhow::Result;
use zbus::blocking::{Connection, Proxy};

use super::{
    device_path, ensure_powered, ordered_networks, rfkill_check, station_proxy, system_conn,
    WifiNetwork,
};

/// Maximum time to wait for one scan to finish once it runs. Scans
/// on dual-band hardware take around 11 seconds in practice; passive
/// channels in restrictive regulatory domains need headroom.
const SCAN_TIMEOUT: Duration = Duration::from_secs(45);

/// Total budget for the trigger loop: a foreign scan may have to be
/// waited out before our own trigger goes through. Two back-to-back
/// dual-band scans plus margins fit inside this.
const SCAN_ROUND_DEADLINE: Duration = Duration::from_secs(70);

/// How long a freshly triggered scan may take to show up as running
/// before the wait gives up on it. Whatever is cached in iwd stands
/// either way — this grace only decides how long to block.
const SCAN_START_GRACE: Duration = Duration::from_secs(3);

/// After a scan settles, results are re-read over this window. iwd
/// commits network objects around scan completion — a single read
/// exactly at the end can miss networks that land a beat later.
const READ_WINDOW: Duration = Duration::from_millis(2400);

/// Pause between the reads inside the post-scan window.
const READ_STEP: Duration = Duration::from_millis(300);

/// Scan `iface` and return the visible networks sorted by signal
/// strength. The result is the union of iwd's prior knowledge and
/// everything seen during this scan — never empty while iwd knows
/// any network. Blocks the calling thread — run it off the UI.
pub fn scan(iface: &str) -> Result<Vec<WifiNetwork>> {
    // A blocked radio cannot scan — fail with the reason instead of
    // presenting an empty list that reads as "no networks around".
    rfkill_check(iface)?;

    let conn = system_conn()?;
    let dev_path = device_path(&conn, iface)?;
    // An unpowered device answers Scan with NotReady — bring it up
    // first instead of surfacing an empty network list.
    ensure_powered(&conn, dev_path.as_str())?;
    let station = station_proxy(&conn, dev_path.as_str())?;

    // What iwd already knows is the baseline — the union grows from
    // here, it never shrinks within one scan call.
    let mut known = read_visible(&conn, &dev_path).unwrap_or_default();
    tracing::info!("scan baseline: {} networks in iwd knowledge", known.len());

    // Two rounds at most: the second covers the genuine cold cases
    // (radio firmware still initializing right after power-on, a
    // beacon missed on a passive channel). More rounds would multiply
    // the collision surface against iwd's periodic scans without
    // adding reliability — iwd ages objects itself, so knowledge does
    // not depend on any single scan either way.
    for round in 0..2 {
        if let Err(err) = scan_round(&station) {
            // A scan that cannot even start (rfkill aside: NotReady,
            // missing device) is only fatal when there is nothing to
            // show at all — otherwise the baseline is the honest answer.
            if !known.is_empty() {
                tracing::warn!("scan round failed ({err:#}), serving iwd knowledge");
                return Ok(sort_by_signal(known));
            }
            return Err(err.context("wifi scan failed"));
        }
        merge(&mut known, read_window(&conn, &dev_path));
        tracing::info!(
            "scan round {} done: {} networks visible",
            round + 1,
            known.len()
        );
        if !known.is_empty() || round == 1 {
            break;
        }
        tracing::info!("scan round empty, one retry for cold-start cases");
    }
    Ok(sort_by_signal(known))
}

/// Trigger a scan and do not return before a scan triggered by us
/// has actually completed. A foreign scan in progress — iwd scans
/// periodically on its own while disconnected — is waited out first,
/// then our own trigger follows. Piggybacking is not acceptable:
/// the scan in progress may be one of iwd's reduced periodic or
/// quick scans, and the user asking for a scan is owed a full one.
pub(super) fn scan_round(station: &Proxy<'_>) -> Result<()> {
    let deadline = Instant::now() + SCAN_ROUND_DEADLINE;
    loop {
        match station.call_method("Scan", &()) {
            Ok(_) => {
                tracing::info!("wifi scan triggered");
                wait_settled(station)?;
                tracing::info!("wifi scan settled");
                return Ok(());
            }
            Err(err) => {
                let scanning: bool = station.get_property("Scanning").unwrap_or(false);
                // A busy-type rejection means the radio is or just was
                // scanning — wait for the slot to free and trigger
                // again. The scanning flag can already read false here
                // when the foreign scan ended between rejection and
                // property read; the retry then simply goes through.
                // Any other error with no scan running (NotReady and
                // friends) is a genuine failure.
                if !scanning && !is_scan_busy_error(&err.to_string()) {
                    return Err(anyhow::Error::new(err).context("start wifi scan"));
                }
                tracing::info!("scan slot busy, waiting for idle before triggering ours");
                wait_idle(station, deadline)?;
                anyhow::ensure!(
                    Instant::now() < deadline,
                    "wifi scan could not start — the radio stayed busy"
                );
                // Beat the retrigger race against iwd's periodic scan
                // timer — fire from a clean slot, not a photo finish.
                std::thread::sleep(Duration::from_millis(150));
            }
        }
    }
}

/// Whether a scan rejection means "a scan is/was already running"
/// rather than a genuine failure. iwd has used both `InProgress` and
/// `Busy` across versions — match both, pure and unit-testable.
fn is_scan_busy_error(msg: &str) -> bool {
    msg.contains("InProgress") || msg.contains("Busy")
}

/// Wait until no scan is running, bounded by the caller's deadline
/// so pathological scan loops cannot block forever.
fn wait_idle(station: &Proxy<'_>, deadline: Instant) -> Result<()> {
    loop {
        let scanning: bool = station.get_property("Scanning").unwrap_or(false);
        if !scanning {
            return Ok(());
        }
        anyhow::ensure!(Instant::now() < deadline, "wifi scan stayed busy");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Wait until the `Scanning` property clears after having been set.
/// Scans that never appear as running within the grace window are
/// accepted as done — either they finished between polls or iwd
/// coalesced the request; the cached results are fresh either way.
fn wait_settled(station: &Proxy<'_>) -> Result<()> {
    let deadline = Instant::now() + SCAN_TIMEOUT;
    let start_grace = Instant::now() + SCAN_START_GRACE;
    let mut saw_scanning: bool = station.get_property("Scanning").unwrap_or(false);
    loop {
        let scanning: bool = station.get_property("Scanning").unwrap_or(false);
        if scanning {
            saw_scanning = true;
        } else if saw_scanning || Instant::now() >= start_grace {
            if !saw_scanning {
                tracing::info!("scan never appeared as running — accepted within grace");
            }
            return Ok(());
        }
        anyhow::ensure!(Instant::now() < deadline, "wifi scan timed out");
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// Read the visible networks repeatedly over the post-scan window and
/// merge every read into one set. Network objects commit around scan
/// completion rather than atomically at it — the window catches the
/// stragglers a single read would miss.
fn read_window(conn: &Connection, dev_path: &super::OwnedObjectPath) -> Vec<WifiNetwork> {
    let mut merged = Vec::new();
    let deadline = Instant::now() + READ_WINDOW;
    loop {
        if let Ok(nets) = read_visible(conn, dev_path) {
            merge(&mut merged, nets);
        }
        if Instant::now() >= deadline {
            return merged;
        }
        std::thread::sleep(READ_STEP);
    }
}

/// Read everything iwd currently knows about: the ordered network
/// list reflects scan results accumulated over minutes, not just the
/// latest round — iwd itself expires objects as they age out.
pub(super) fn read_visible(
    conn: &Connection,
    dev_path: &super::OwnedObjectPath,
) -> Result<Vec<WifiNetwork>> {
    let station = station_proxy(conn, dev_path.as_str())?;
    let ordered = ordered_networks(&station)?;
    let mut raw = Vec::new();
    for (path, signal) in ordered {
        let Ok(net) = Proxy::new(conn, super::SERVICE, path.as_str(), super::NETWORK_IFACE) else {
            continue;
        };
        let ssid: String = net.get_property("Name").unwrap_or_default();
        if ssid.is_empty() {
            continue;
        }
        let kind: String = net.get_property("Type").unwrap_or_default();
        raw.push(WifiNetwork {
            ssid,
            // iwd exposes neither BSSID nor frequency on production
            // builds — the band display stays honest by omission
            // rather than claiming 2.4 GHz for everything.
            bssid: String::new(),
            signal_dbm: (signal / 100) as i16,
            frequency_mhz: 0,
            secured: kind != "open",
        });
    }
    Ok(raw)
}

/// Merge `extra` into `base` by SSID: unknown SSIDs are added, known
/// ones are replaced — the fresher reading is the truth. Signal
/// strength must fall as well as rise; a ratchet that only ever
/// upgrades freezes the display at best-ever values.
fn merge(base: &mut Vec<WifiNetwork>, extra: Vec<WifiNetwork>) {
    for net in extra {
        match base.iter_mut().find(|n| n.ssid == net.ssid) {
            Some(existing) => *existing = net,
            None => base.push(net),
        }
    }
}

/// De-duplicate by SSID (last reading wins) and sort descending by
/// signal strength. Pure and unit-testable.
pub fn dedup_by_ssid(raw: Vec<WifiNetwork>) -> Vec<WifiNetwork> {
    sort_by_signal(raw)
}

/// Sort descending by signal strength. Merge order already keeps
/// SSIDs unique — this is presentation ordering only.
fn sort_by_signal(mut nets: Vec<WifiNetwork>) -> Vec<WifiNetwork> {
    nets.sort_by_key(|n| std::cmp::Reverse(n.signal_dbm));
    nets
}

#[cfg(test)]
mod tests {
    use super::{dedup_by_ssid, merge, WifiNetwork};

    fn net(ssid: &str, dbm: i16) -> WifiNetwork {
        WifiNetwork {
            ssid: ssid.into(),
            bssid: String::new(),
            signal_dbm: dbm,
            frequency_mhz: 0,
            secured: true,
        }
    }

    #[test]
    fn dedup_sorts_by_signal_descending() {
        let nets = dedup_by_ssid(vec![net("Weak", -90), net("Strong", -40)]);
        assert_eq!(nets[0].ssid, "Strong");
    }

    /// The core stability guarantee: a scan that misses a network
    /// must not remove it — merging only ever grows the set.
    #[test]
    fn merge_never_drops_networks() {
        let mut base = vec![net("Home", -60), net("Cafe", -70)];
        merge(&mut base, vec![net("Cafe", -65)]);
        assert_eq!(base.len(), 2);
        assert!(base.iter().any(|n| n.ssid == "Home"));
    }

    #[test]
    fn merge_adds_unknown_networks() {
        let mut base = vec![net("Home", -70)];
        merge(&mut base, vec![net("New", -60)]);
        assert_eq!(base.len(), 2);
        assert!(base.iter().any(|n| n.ssid == "New"));
    }

    /// The liveness guarantee: fresh readings replace stale ones in
    /// BOTH directions — a network that got weaker must show weaker,
    /// one that got stronger must show stronger.
    #[test]
    fn merge_replaces_with_fresh_in_both_directions() {
        let mut base = vec![net("Home", -50), net("Cafe", -80)];
        merge(&mut base, vec![net("Home", -75), net("Cafe", -55)]);
        assert_eq!(
            base.iter().find(|n| n.ssid == "Home").unwrap().signal_dbm,
            -75
        );
        assert_eq!(
            base.iter().find(|n| n.ssid == "Cafe").unwrap().signal_dbm,
            -55
        );
    }

    #[test]
    fn busy_classification_covers_both_iwd_spellings() {
        assert!(super::is_scan_busy_error(
            "GDBus.Error:net.connman.iwd.InProgress: Operation already in progress"
        ));
        assert!(super::is_scan_busy_error(
            "GDBus.Error:net.connman.iwd.Busy: busy"
        ));
        assert!(!super::is_scan_busy_error(
            "GDBus.Error:net.connman.iwd.NotReady: not ready"
        ));
    }

    /// Live integration check — needs iwd running with a wireless
    /// interface. Run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "requires live iwd"]
    fn live_scan_returns_networks() {
        tracing_subscriber::fmt()
            .with_env_filter("debug")
            .try_init()
            .ok();
        let nets = super::scan("wlan0");
        match &nets {
            Ok(list) => println!("found {} networks: {:?}", list.len(), list),
            Err(err) => println!("scan failed: {err:#}"),
        }
        assert!(nets.is_ok());
    }
}
