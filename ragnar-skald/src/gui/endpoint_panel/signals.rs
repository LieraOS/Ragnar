// Copyright (C) Jörg Schröder
//! Signal wiring for the endpoint panel — one handler per control.
//!
//! Split out of `mod.rs` for size only; being a child module it
//! implements [`EndpointPanel`] methods with full access to the
//! panel's private fields, so the wiring reads exactly as before.

use std::rc::Rc;

use gtk4::prelude::*;

use super::{mirror_volume, EndpointPanel};
use crate::pipewire::types::MAX_VOLUME;

impl EndpointPanel {
    /// Wire all widget signals to backend commands.
    pub(super) fn connect_signals(&self) {
        // Row selection = choose endpoint + make it the session default.
        let endpoints = Rc::clone(&self.endpoints);
        let ids = Rc::clone(&self.row_ids);
        let selected_id = Rc::clone(&self.selected_id);
        let backend = Rc::clone(&self.backend);
        let updating = Rc::clone(&self.updating);
        let direction = self.direction;
        let scale = self.scale.clone();
        let percent = self.percent_label.clone();
        let mute = self.mute_check.clone();
        let boost = self.boost.widget().clone();
        let on_select = Rc::clone(&self.on_select);
        let on_raw_select = Rc::clone(&self.on_raw_select);
        self.device_list.connect_row_selected(move |_list, row| {
            if updating.get() {
                return;
            }
            let Some(row) = row else { return };
            let idx = row.index();
            if idx < 0 {
                return;
            }
            let Some(&id) = ids.borrow().get(idx as usize) else {
                return;
            };
            selected_id.set(Some(id));
            if let Some(cb) = on_select.borrow().as_ref() {
                cb(id);
            }
            let map = endpoints.borrow();
            if let Some(ep) = map.get(&id) {
                // Split-state guard: while a chain is loaded, a real
                // device must never be selected directly. Output: apps
                // would route around the fx chain while its output
                // link still feeds the sink — summed signal clips.
                // Input: apps bypass the mic chain while its stages
                // keep running — the filter then "does nothing" for
                // no visible reason. Picking raw hardware = the chain
                // must go down first.
                if !ep.name.starts_with("skald.")
                    && map.values().any(|e| e.name.starts_with("skald."))
                {
                    if let Some(cb) = on_raw_select.borrow().as_ref() {
                        cb();
                    }
                }
                backend.set_default(&ep.name, direction);
                // Mirror state into controls without echoing commands.
                updating.set(true);
                let pct = f64::from(ep.volume) * 100.0;
                mirror_volume(&scale, &percent, boost.is_active(), pct);
                mute.set_active(ep.muted);
                updating.set(false);
            }
        });

        // Slider → flat volume on all channels.
        let backend = Rc::clone(&self.backend);
        let selected_id = Rc::clone(&self.selected_id);
        let updating = Rc::clone(&self.updating);
        let percent = self.percent_label.clone();
        self.scale.connect_value_changed(move |scale| {
            let pct = scale.value();
            percent.set_label(&format!("{pct:.0} %"));
            if updating.get() {
                return;
            }
            if let Some(id) = selected_id.get() {
                backend.set_volume(id, (pct / 100.0) as f32);
            }
        });

        // Mute checkbox → Props.mute.
        // (gtk4::Switch is unusable on some GTK 4.18 builds — it
        // stack-overflows in layout — so a CheckButton carries mute.)
        let backend = Rc::clone(&self.backend);
        let selected_id = Rc::clone(&self.selected_id);
        let updating = Rc::clone(&self.updating);
        self.mute_check.connect_toggled(move |check| {
            if !updating.get() {
                if let Some(id) = selected_id.get() {
                    backend.set_mute(id, check.is_active());
                }
            }
        });

        // A user flip of the boost preference widens the slider range;
        // disabling clamps an over-driven level back to 100 %. The
        // signal only ever fires on user clicks — the control keeps
        // the state itself free of programmatic writes.
        let scale = self.scale.clone();
        self.boost.set_on_toggle(move |active| {
            let upper = if active {
                f64::from(MAX_VOLUME) * 100.0
            } else {
                100.0
            };
            scale.adjustment().set_upper(upper);
            if !active && scale.value() > 100.0 {
                scale.set_value(100.0); // emits value_changed → backend
            }
        });
    }
}
