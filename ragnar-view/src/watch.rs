// Copyright (C) 2022-2026 Jörg Schröder, LieraOS Project
//! Change watching: the desktop rebuilds its icons when the
//! desktop directory, mounted volumes or the arrangement settings
//! change — debounced through the normal refresh path.

use crate::desktop::Surface;
use crate::items;
use gtk4::prelude::*;
use std::rc::Rc;

impl Surface {
    /// Rebuild icons when ~/Desktop, volumes, the primary monitor
    /// or the arrangement/sort settings change.
    pub(crate) fn watch(self: &Rc<Self>) {
        if let Ok(mon) = items::desktop_dir()
            .monitor_directory(gio::FileMonitorFlags::NONE, None::<&gio::Cancellable>)
        {
            let s = self.clone();
            mon.connect_changed(move |_, _, _, _| s.refresh());
            std::mem::forget(mon); // keep the monitor alive for the app lifetime
        }
        let vm = gio::VolumeMonitor::get();
        for sig in ["mount-added", "mount-removed", "mount-changed"] {
            let s = self.clone();
            vm.connect_local(sig, false, move |_| {
                s.refresh();
                None
            });
        }
        std::mem::forget(vm);
        if let Some(cfg) = &self.settings {
            let s = self.clone();
            cfg.connect_changed(Some("arrange"), move |_, _| s.refresh());
            let s = self.clone();
            cfg.connect_changed(Some("sort-by"), move |_, _| s.resort());
        }
    }
}
