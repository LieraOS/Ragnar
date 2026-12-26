// Copyright (C) 2022-2026 Jörg Schröder, LieraOS Project
//! Rubber-band selection: press on empty desktop drags out a
//! rectangle, every icon whose center falls inside is selected.
//!
//! Lifecycle rule that keeps this widget zombie-free: the band
//! widget and the `rubber` state exist strictly together. Every
//! path that clears the state removes the widget, every begin
//! removes a previous band first — a second press during a drag
//! (or any swallowed release event) can therefore never strand a
//! rectangle on the desktop.

use crate::desktop::Surface;
use gtk4::prelude::*;
use std::rc::Rc;

/// Pure geometry: is the icon center inside the dragged rect?
/// Extracted so the hit math is unit-testable without a display.
fn rect_contains(x0: f64, y0: f64, x1: f64, y1: f64, cx: f64, cy: f64) -> bool {
    cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1
}

impl Surface {
    /// Begin a rubber-band rectangle at (x, y) on empty desktop.
    pub(crate) fn begin_rubber(self: &Rc<Self>, x: f64, y: f64) {
        // Never leak: a previous band goes first. This fires when a
        // drag's release was swallowed (button combinations can eat
        // release events) and the next press finds a stale band.
        self.remove_rubber();
        self.clear_selection();
        let band = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        band.add_css_class("rubber-band");
        // Purely visual: never hit-testable, so the band can neither
        // eat clicks meant for icons nor shadow them in `pick`.
        band.set_can_target(false);
        self.fixed.put(&band, x, y);
        *self.rubber.borrow_mut() = Some((band.clone().upcast(), (x, y)));
    }

    /// Drop the band widget if one exists — the single funnel every
    /// end-of-life path goes through, so state and widget never
    /// part ways.
    fn remove_rubber(&self) {
        if let Some((band, _)) = self.rubber.borrow_mut().take() {
            self.fixed.remove(&band);
        }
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
        let Some((_, (ax, ay))) = self.rubber.borrow().clone() else {
            return false;
        };
        self.remove_rubber();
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
            if rect_contains(x0, y0, x1, y1, cx, cy) {
                if let Some(w) = self.icon_of(&id) {
                    w.add_css_class("selected");
                    self.sel.borrow_mut().insert(id);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::rect_contains;

    /// Center inside the rect is selected, outside is not — the
    /// four edges are inclusive, a hair outside is out.
    #[test]
    fn inside_outside_edges() {
        assert!(rect_contains(10.0, 10.0, 100.0, 100.0, 50.0, 50.0));
        assert!(rect_contains(10.0, 10.0, 100.0, 100.0, 10.0, 10.0));
        assert!(rect_contains(10.0, 10.0, 100.0, 100.0, 100.0, 100.0));
        assert!(!rect_contains(10.0, 10.0, 100.0, 100.0, 9.9, 50.0));
        assert!(!rect_contains(10.0, 10.0, 100.0, 100.0, 50.0, 100.1));
    }

    /// A rect dragged bottom-up/left-right arrives normalized at the
    /// caller — the predicate itself does not care about direction.
    #[test]
    fn zero_width_rect_matches_only_exact_column() {
        assert!(rect_contains(50.0, 0.0, 50.0, 100.0, 50.0, 50.0));
        assert!(!rect_contains(50.0, 0.0, 50.0, 100.0, 51.0, 50.0));
    }
}
