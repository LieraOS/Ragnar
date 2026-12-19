// Copyright (C) Jörg Schröder
//! Boost preference control — the "up to 150 %" checkbox.
//!
//! Boost is a pure user preference: it widens the permitted volume
//! range, nothing more. The state persists in `settings.json` and
//! changes exclusively on user clicks — no sync logic, volume event
//! or widget rebuild may ever flip it. (The original bug: the state
//! lived only inside the widget and was reconstructed from the
//! current volume, so it silently vanished on every mixer restart
//! unless the level happened to sit above 100 % at that moment —
//! looking exactly like "scrolling down removed the checkmark".)

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::CheckButton;

use crate::config::{AppSettings, ConfigPersistence};
use crate::gui::debounced_save::save_now;
use crate::pipewire::types::Direction;

/// Callback slot for the range reaction — the endpoint panel widens
/// or narrows its volume slider when the preference flips.
type OnToggle = Rc<RefCell<Option<std::boxed::Box<dyn Fn(bool)>>>>;

/// The boost checkbox plus its persisted preference.
pub struct BoostControl {
    check: CheckButton,
    on_toggle: OnToggle,
}

impl BoostControl {
    /// Build the control for one direction.
    ///
    /// Boost is an output-only feature: on input endpoints the slider
    /// drives the hardware ADC gain directly, and any value beyond
    /// unity clips the capture path hard — the checkbox stays
    /// invisible there and never loads or writes preference state.
    pub fn new(
        direction: Direction,
        settings: Rc<RefCell<AppSettings>>,
        persist: Rc<ConfigPersistence>,
    ) -> Self {
        let is_output = direction == Direction::Output;
        let check = CheckButton::builder()
            .label("Verstärkung (bis 150 %)")
            .sensitive(false)
            .visible(is_output)
            .build();

        // Restore the persisted preference BEFORE wiring the handler —
        // construction itself must never write the config file.
        if is_output {
            check.set_active(settings.borrow().audio_config().boost_enabled);
        }

        let on_toggle: OnToggle = Rc::new(RefCell::new(None));
        {
            let on_toggle = Rc::clone(&on_toggle);
            check.connect_toggled(move |c| {
                // Nothing sets the state programmatically after
                // construction, so every signal emission is a user
                // click — the one and only writer of the preference.
                let active = c.is_active();
                if is_output {
                    settings.borrow_mut().audio_config_mut().boost_enabled = active;
                    save_now(&settings, &persist);
                }
                if let Some(cb) = on_toggle.borrow().as_ref() {
                    cb(active);
                }
            });
        }

        Self { check, on_toggle }
    }

    /// The widget for embedding into the toggles row.
    pub fn widget(&self) -> &CheckButton {
        &self.check
    }

    /// Current preference state — the slider range derives from it.
    pub fn is_active(&self) -> bool {
        self.check.is_active()
    }

    /// Enable/disable alongside the sibling volume controls.
    pub fn set_sensitive(&self, sensitive: bool) {
        self.check.set_sensitive(sensitive);
    }

    /// Register the range reaction fired after user toggles.
    pub fn set_on_toggle(&self, cb: impl Fn(bool) + 'static) {
        *self.on_toggle.borrow_mut() = Some(std::boxed::Box::new(cb));
    }
}
