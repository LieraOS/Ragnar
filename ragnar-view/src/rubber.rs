// Copyright (C) 2022-2026 Jörg Schröder, LieraOS Project
//! Rubber-band selection: press on empty desktop drags out a
//! rectangle, every icon whose center falls inside is selected.

use crate::desktop::Surface;
use gtk4::prelude::*;
use std::rc::Rc;

impl Surface {
    /// Begin a rubber-band rectangle at (x, y) on empty desktop.
    pub(crate) fn begin_rubber(self: &Rc<Self>, x: f64, y: f64) {
        self.clear_selection();
        let band = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        band.add_css_class("rubber-band");
        self.fixed.put(&band, x, y);
        *self.rubber.borrow_mut() = Some((band.clone().upcast(), (x, y)));
    }

    /// Resize the rubber band to the pointer.
    pub(crate) fn update_rubber(&self, x: f64, y: f64) {
        let Some((band, (ax, ay))) = self.rubber.borrow().clone() else {
            return;
        };
        let (rx, rw) = (ax.min(x), (x - ax).abs());
        let (ry, rh) = (ay.min(y), (y - ay).abs());
        self.fixed.move_(&band, rx, ry);
        band.set_size_request(rw.max(1.0) as i32, rh.max(1.0) as i32);
    }

    /// True while a rubber band is being dragged out — the window's
    /// motion handler asks before treating movement as band resize.
    pub(crate) fn rubber_active(&self) -> bool {
        self.rubber.borrow().is_some()
    }

    /// Finish the rubber band: select every icon inside the rect.
    /// Returns true when a band was active.
    pub(crate) fn end_rubber(&self, x: f64, y: f64) -> bool {
        let Some((band, (ax, ay))) = self.rubber.borrow_mut().take() else {
            return false;
        };
        self.fixed.remove(&band);
        let (x0, x1) = (ax.min(x), ax.max(x));
        let (y0, y1) = (ay.min(y), ay.max(y));
        if (x1 - x0) + (y1 - y0) < 8.0 {
            return false; // was just a click — clear_selection already ran
        }
        let pos = self.positions_of();
        for id in self.shown.borrow().clone() {
            let Some(&(ix, iy)) = pos.get(&id) else {
                continue;
            };
            let (cx, cy) = (
                ix as f64 + crate::layout::ICON_W as f64 * 0.5,
                iy as f64 + crate::layout::ICON_H as f64 * 0.5,
            );
            let inside = cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1;
            if inside {
                if let Some(w) = self.icon_of(&id) {
                    w.add_css_class("selected");
                    self.sel.borrow_mut().insert(id);
                }
            }
        }
        true
    }
}
