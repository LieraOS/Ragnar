// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
//! Fullscreen watcher — tracks which OUTPUT is hidden under a
//! fullscreen toplevel, so each monitor's wallpaper pauses only
//! when its own screen is covered. A video on the left display
//! must not freeze the snow still visible on the right one.
//!
//! Protocol flow: wl_output globals get their connector names via
//! xdg-output (the same names GTK reports for its monitors), and
//! toplevel handles report both their fullscreen state and the
//! outputs they sit on. Everything collapses into a set of covered
//! connector names the scenes read once per frame — one mutex,
//! held for nanoseconds. A missing protocol or dead compositor
//! simply leaves the set empty, and nothing ever pauses.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_client::protocol::{wl_output::WlOutput, wl_registry};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::{self, ZxdgOutputManagerV1},
    zxdg_output_v1::{self, ZxdgOutputV1},
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

/// Shared truth: connector names currently hidden under a
/// fullscreen toplevel. Written by the watcher thread, read per
/// frame by the scenes.
pub type CoverSet = Arc<Mutex<HashSet<String>>>;

struct State {
    /// xdg-output manager once the registry offers it.
    xdg_mgr: Option<ZxdgOutputManagerV1>,
    /// wl_outputs bound before the manager arrived — registry
    /// order is the compositor's choice, so both orders must work.
    pending: Vec<WlOutput>,
    /// xdg-output objects — they must stay alive or their name
    /// events stop coming. Keyed by the wl_output they describe.
    xdg_outputs: HashMap<wayland_client::backend::ObjectId, ZxdgOutputV1>,
    /// wl_output object id → connector name once known.
    names: HashMap<wayland_client::backend::ObjectId, String>,
    /// Toplevel id → (fullscreen?, connector names it sits on).
    toplevels: HashMap<wayland_client::backend::ObjectId, (bool, HashSet<String>)>,
    /// Toplevel id → raw output object ids (resolution to names
    /// happens lazily, because a toplevel can sit on an output
    /// whose name has not been delivered yet).
    raw_outputs: HashMap<wayland_client::backend::ObjectId, HashSet<wayland_client::backend::ObjectId>>,
    /// The collapsed per-connector answer the scenes consume.
    covered: CoverSet,
}

impl State {
    /// Recompute which connectors are hidden right now: every
    /// output of every fullscreen toplevel, resolved to names
    /// where already known.
    fn update(&mut self) {
        let mut cov: HashSet<String> = HashSet::new();
        for (id, (fs, _)) in &self.toplevels {
            if !fs {
                continue;
            }
            if let Some(raws) = self.raw_outputs.get(id) {
                for raw in raws {
                    if let Some(n) = self.names.get(raw) {
                        cov.insert(n.clone());
                    }
                }
            }
        }
        if let Ok(mut set) = self.covered.lock() {
            *set = cov;
        }
    }
}

/// Spawn the watcher thread, return the shared cover set.
pub fn start() -> CoverSet {
    let covered: CoverSet = Arc::new(Mutex::new(HashSet::new()));
    let cov = covered.clone();
    std::thread::spawn(move || {
        let Ok(conn) = Connection::connect_to_env() else {
            eprintln!("ragnar-livewall: no wayland connection for watcher");
            return;
        };
        let mut queue = conn.new_event_queue::<State>();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());
        let mut state = State {
            xdg_mgr: None,
            pending: Vec::new(),
            xdg_outputs: HashMap::new(),
            names: HashMap::new(),
            toplevels: HashMap::new(),
            raw_outputs: HashMap::new(),
            covered: cov,
        };
        let _ = queue.roundtrip(&mut state);
        while queue.blocking_dispatch(&mut state).is_ok() {}
    });
    covered
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version, .. } = event {
            match interface.as_str() {
                "zwlr_foreign_toplevel_manager_v1" => {
                    registry.bind::<ZwlrForeignToplevelManagerV1, _, _>(name, 1, qh, ());
                }
                "wl_output" => {
                    let out: WlOutput = registry.bind::<WlOutput, _, _>(name, version.min(2), qh, ());
                    // Resolve immediately when possible, queue otherwise.
                    if let Some(mgr) = &state.xdg_mgr {
                        let x = mgr.get_xdg_output(&out, qh, ());
                        state.xdg_outputs.insert(out.id(), x);
                    } else {
                        state.pending.push(out);
                    }
                }
                "zxdg_output_manager_v1" => {
                    let mgr: ZxdgOutputManagerV1 =
                        registry.bind::<ZxdgOutputManagerV1, _, _>(name, version.min(3), qh, ());
                    for out in state.pending.drain(..) {
                        let x = mgr.get_xdg_output(&out, qh, ());
                        state.xdg_outputs.insert(out.id(), x);
                    }
                    state.xdg_mgr = Some(mgr);
                }
                _ => {}
            }
        }
    }
}

// wl_output itself carries nothing we need — the name comes
// from xdg-output. The binding exists only so that objects
// stay referenced and events have a home.
impl Dispatch<WlOutput, ()> for State {
    fn event(
        _state: &mut Self,
        _: &WlOutput,
        _: wayland_client::protocol::wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgOutputManagerV1, ()> for State {
    fn event(
        _state: &mut Self,
        _: &ZxdgOutputManagerV1,
        _: zxdg_output_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgOutputV1, ()> for State {
    fn event(
        state: &mut Self,
        xout: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The name event carries the connector string ("DP-1",
        // "HDMI-A-1") — the very same GTK reports per monitor.
        if let zxdg_output_v1::Event::Name { name } = event {
            if let Some((wl_id, _)) = state
                .xdg_outputs
                .iter()
                .find(|(_, x)| x.id() == xout.id())
                .map(|(k, _)| (k.clone(), ()))
            {
                state.names.insert(wl_id, name);
                state.update();
            }
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = event {
            state.toplevels.insert(toplevel.id(), (false, HashSet::new()));
            state.raw_outputs.insert(toplevel.id(), HashSet::new());
        }
    }

    /// The `toplevel` event creates a child object — teach the
    /// queue which data type its Dispatch impl expects.
    fn event_created_child(
        _opcode: u16,
        qhandle: &QueueHandle<Self>,
    ) -> std::sync::Arc<dyn wayland_client::backend::ObjectData> {
        qhandle.make_data::<ZwlrForeignToplevelHandleV1, _>(())
    }
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::Event;
        match event {
            // The state array is raw u32 flags; 3 is fullscreen
            // per the protocol XML.
            Event::State { state: bytes } => {
                let fs = bytes
                    .chunks_exact(4)
                    .any(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]]) == 3);
                if let Some(t) = state.toplevels.get_mut(&handle.id()) {
                    t.0 = fs;
                }
                state.update();
            }
            Event::OutputEnter { output } => {
                if let Some(raws) = state.raw_outputs.get_mut(&handle.id()) {
                    raws.insert(output.id());
                }
                state.update();
            }
            Event::OutputLeave { output } => {
                if let Some(raws) = state.raw_outputs.get_mut(&handle.id()) {
                    raws.remove(&output.id());
                }
                state.update();
            }
            Event::Closed => {
                state.toplevels.remove(&handle.id());
                state.raw_outputs.remove(&handle.id());
                state.update();
            }
            _ => {}
        }
    }
}
