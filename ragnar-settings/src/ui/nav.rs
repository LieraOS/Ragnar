// Copyright (C) Jörg Schröder
//! In-app navigation hook: lets any panel jump to another panel
//! without holding a reference to the window.
//!
//! Panels are built lazily as plain widgets and never see the
//! `SettingsWindow` they land in, so a row inside e.g. the language
//! panel cannot call `open_panel` directly. The window registers a
//! closure here once at construction (holding only a weak reference
//! to itself); panels call [`navigate_to`]. The app is single-window
//! and GTK runs on one thread, so a thread-local slot is sufficient.

use std::cell::RefCell;

/// The registered panel-navigation closure — boxed because the
/// slot must stay type-erased for any closure shape the window picks.
type NavigateFn = Box<dyn Fn(&str)>;

thread_local! {
    static NAVIGATE: RefCell<Option<NavigateFn>> = const { RefCell::new(None) };
}

/// Register the window's panel-opening closure once at startup.
pub fn register(f: impl Fn(&str) + 'static) {
    NAVIGATE.with(|n| *n.borrow_mut() = Some(Box::new(f)));
}

/// Jump to the embedded panel `id` (registry id, e.g. "input").
/// No-op when no window has registered yet.
pub fn navigate_to(panel_id: &str) {
    NAVIGATE.with(|n| {
        if let Some(f) = n.borrow().as_ref() {
            f(panel_id);
        }
    });
}
