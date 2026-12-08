// Copyright (C) 2022-2026 Jörg Schröder, LieraOS Project
//! Canvas rebuilding: re-enumerate the desktop items, lay them out
//! per monitor section and rebuild the icon widgets — debounced so
//! bursts of file or mount signals collapse into one rebuild.

use crate::desktop::Surface;
use crate::items::{self};
use crate::layout::{self, Arrange};
use gtk4::prelude::*;
use std::rc::Rc;

impl Surface {
    /// Sorting re-flows the icons: forget their positions (unless
    /// auto-arranged) so they take grid cells in the new order.
    pub(crate) fn resort(self: &Rc<Self>) {
        if self.arrange() != Arrange::Auto {
            let ids = self.shown.borrow().clone();
            if let Some(p) = self.shared.borrow_mut().get_mut(&self.conn) {
                ids.iter().for_each(|id| {
                    p.remove(id);
                });
            }
        }
        self.refresh();
    }

    /// Debounced rebuild: bursts of file/mount signals collapse into
    /// one refresh, always run from a timeout so no widget is
    /// destroyed while one of its own handlers is still on the stack.
    pub fn refresh(self: &Rc<Self>) {
        if self.pending.replace(true) {
            return;
        }
        let s = self.clone();
        gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
            s.pending.set(false);
            s.refresh_now();
        });
    }

    /// Re-enumerate items, lay them out and rebuild the canvas.
    /// An item shows on a monitor iff its id lives in that monitor's
    /// layout section — or, on the primary only, when no connected
    /// output has claimed it.
    fn refresh_now(self: &Rc<Self>) {
        self.selected.replace(None);
        self.sel.borrow_mut().clear();
        while let Some(c) = self.fixed.first_child() {
            self.fixed.remove(&c);
        }
        let list = items::enumerate(self.sort());
        let connected = self.connected();
        let mut mine = self
            .shared
            .borrow()
            .get(&self.conn)
            .cloned()
            .unwrap_or_default();
        let mut claim: Vec<String> = Vec::new();
        let mut visible: Vec<String> = Vec::new();
        for it in &list {
            let id = it.id();
            if mine.contains_key(&id) {
                visible.push(id);
                continue;
            }
            if !self.primary {
                continue;
            }
            let home = self
                .shared
                .borrow()
                .iter()
                .find(|(c, p)| *c != &self.conn && p.contains_key(&id))
                .map(|(c, _)| c.clone());
            match home {
                // Lives on a monitor that is attached right now.
                Some(c) if connected.contains(&c) => {}
                // Unassigned — or assigned to a monitor that is
                // unplugged; the primary claims it.
                _ => {
                    claim.push(id.clone());
                    visible.push(id);
                }
            }
        }
        let spots = layout::place(&visible, &mut mine, self.geo(), self.arrange());
        {
            let mut all = self.shared.borrow_mut();
            for id in &claim {
                for (c, p) in all.iter_mut() {
                    if *c != self.conn && p.remove(id).is_some() {
                        layout::save(c, p);
                    }
                }
            }
            if all.get(&self.conn) != Some(&mine) {
                all.insert(self.conn.clone(), mine.clone());
            }
        }
        layout::save(&self.conn, &mine);
        let mut wmap = self.widgets.borrow_mut();
        wmap.clear();
        {
            let mut im = self.items_map.borrow_mut();
            im.clear();
            for it in &list {
                im.insert(it.id(), it.clone());
            }
        }
        for (it, (x, y)) in list
            .iter()
            .filter(|it| visible.contains(&it.id()))
            .zip(&spots)
        {
            let w = self.icon_widget(it);
            self.fixed.put(&w, *x as f64, *y as f64);
            wmap.insert(it.id(), w);
        }
        drop(wmap);
        *self.shown.borrow_mut() = visible;
    }
}
