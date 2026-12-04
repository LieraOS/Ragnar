// Copyright (C) Jörg Schröder
// Start-menu favorites column — an icon-only app strip left of the
// category column, plus the shared right-click "add/remove favorite"
// popover used by every app row in the menu. Membership lives in
// menu.ini ([favorites] list); the column rebuilds itself on every
// change and hides entirely when nothing resolves.
use super::menu_fav_order::place_relative;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Shared favorites state — cloned into every row/button handler.
/// `col`/`wrap` get linked once the column widget exists (attach).
#[derive(Clone)]
pub struct FavState {
    ids: Rc<RefCell<Vec<String>>>,
    all: Rc<Vec<gio::AppInfo>>,
    col: Rc<RefCell<Option<gtk4::Box>>>,
    wrap: Rc<RefCell<Option<gtk4::Widget>>>,
    /// Set when the list changed but the column was not rebuilt yet.
    /// The rebuild waits for the drag that caused the change to end —
    /// destroying the widget that owns an active drag source crashes.
    dirty: Rc<Cell<bool>>,
    icon_size: i32,
}

impl FavState {
    /// Build the state from the persisted id list and the menu's
    /// full app set (used to resolve icons/launch info).
    pub fn new(ids: Vec<String>, all: Vec<gio::AppInfo>, icon_size: i32) -> Self {
        Self {
            ids: Rc::new(RefCell::new(ids)),
            all: Rc::new(all),
            col: Rc::new(RefCell::new(None)),
            wrap: Rc::new(RefCell::new(None)),
            dirty: Rc::new(Cell::new(false)),
            icon_size,
        }
    }

    /// Link the column box and its surrounding strip, then fill.
    pub fn attach(&self, col: gtk4::Box, wrap: gtk4::Widget) {
        *self.col.borrow_mut() = Some(col);
        *self.wrap.borrow_mut() = Some(wrap);
        self.refresh();
    }

    /// Add or drop a favorite, persist to menu.ini, redraw.
    pub fn toggle(&self, id: &str, add: bool) {
        {
            let mut v = self.ids.borrow_mut();
            if add {
                if !v.iter().any(|x| x == id) {
                    v.push(id.to_string());
                }
            } else {
                v.retain(|x| x != id);
            }
        }
        // Persist on top of a fresh load — only favorites change.
        self.persist();
        self.dirty.set(true);
        self.flush();
    }

    /// Whether the desktop id is currently a favorite.
    pub fn contains(&self, id: &str) -> bool {
        self.ids.borrow().iter().any(|x| x == id)
    }

    /// Persist the current order to menu.ini — the one write path
    /// every mutation funnels through. Redrawing is a separate step
    /// (`flush`) so it never happens inside a drag.
    fn persist(&self) {
        let mut cfg = crate::menucfg::load();
        cfg.favorites = self.ids.borrow().clone();
        crate::menucfg::save(&cfg);
    }

    /// Rebuild the column on the next idle tick if the list changed.
    /// Called from the drag source's `drag-end`, i.e. only after GTK
    /// has finished the drag operation and released the widgets it
    /// was using. Idle again so the rebuild runs outside the signal.
    pub fn flush(&self) {
        if self.dirty.replace(false) {
            let fav = self.clone();
            glib::idle_add_local_once(move || fav.refresh());
        }
    }

    /// Insert `dragged` before or after `target`. The dragged id is
    /// removed first, so the target position is computed in the
    /// shortened list — that keeps within-list moves and fresh drops
    /// from the app list on exactly the same code path. Dropping an
    /// id onto itself is a no-op.
    pub fn insert_relative(&self, dragged: &str, target: &str, after: bool) {
        place_relative(&mut self.ids.borrow_mut(), dragged, target, after);
        self.persist();
        self.dirty.set(true);
    }

    /// Append `dragged` at the end of the list — the drop action for
    /// the column background below the last icon.
    pub fn insert_at_end(&self, dragged: &str) {
        {
            let mut v = self.ids.borrow_mut();
            v.retain(|x| x != dragged);
            v.push(dragged.to_string());
        }
        self.persist();
        self.dirty.set(true);
    }

    /// Refill the column; hide the whole strip when nothing resolves.
    pub fn refresh(&self) {
        let (col, wrap) = match (self.col.borrow().clone(), self.wrap.borrow().clone()) {
            (Some(c), Some(w)) => (c, w),
            _ => return,
        };
        while let Some(c) = col.first_child() {
            col.remove(&c);
        }
        let mut any = false;
        for id in self.ids.borrow().iter() {
            if let Some(app) = self
                .all
                .iter()
                .find(|a| a.id().map(|i| i.as_str() == id).unwrap_or(false))
            {
                col.append(&fav_button(app, self.icon_size, self));
                any = true;
            }
        }
        wrap.set_visible(any);
    }
}

/// Attach a drag source offering the desktop id as a plain string —
/// the single payload type every drop target in the menu accepts.
/// Used by favorite buttons (reordering) and app rows alike, so a
/// drag from the app list into the favorites works with no extra
/// wiring at the source side.
pub fn wire_drag_source<W: gtk4::prelude::IsA<gtk4::Widget>>(w: &W, id: &str, fav: &FavState) {
    let src = gtk4::DragSource::new();
    src.set_actions(gtk4::gdk::DragAction::COPY);
    let id = id.to_string();
    src.connect_prepare(move |_, _, _| Some(gtk4::gdk::ContentProvider::for_value(&id.to_value())));
    // The drag is over once drag-end fires — only now may the column
    // that may contain this very source be rebuilt.
    let fav = fav.clone();
    src.connect_drag_end(move |_, _, _| fav.flush());
    w.add_controller(src);
}

/// Drop handling shared by every insertion target: read the dragged
/// desktop id and hand it to `f` together with the drop coordinates.
fn string_drop<W: gtk4::prelude::IsA<gtk4::Widget>>(w: &W, f: impl Fn(&str, f64, f64) + 'static) {
    let target = gtk4::DropTarget::new(glib::types::Type::STRING, gtk4::gdk::DragAction::COPY);
    target.connect_drop(move |_, value, x, y| {
        if let Ok(id) = value.get::<String>() {
            f(&id, x, y);
            true
        } else {
            false
        }
    });
    w.add_controller(target);
}

/// One icon-only favorite button — click launches, right-click
/// offers the add/remove popover (remove, since it is a favorite),
/// dragging reorders. The button is also an insertion target: a
/// drop in its upper half lands BEFORE it, lower half AFTER it; the
/// matching edge highlight (drop-before/drop-after CSS classes,
/// styled in menu.rs) tells the user where the icon will land.
fn fav_button(app: &gio::AppInfo, icon_size: i32, fav: &FavState) -> gtk4::Widget {
    let icon = app
        .icon()
        .map(|i| gtk4::Image::from_gicon(&i))
        .unwrap_or_else(|| gtk4::Image::from_icon_name("application-x-executable-symbolic"));
    // Slightly larger than list icons — the column carries no text.
    icon.set_pixel_size(icon_size + 8);
    let b = gtk4::Button::new();
    b.set_child(Some(&icon));
    b.set_has_frame(false);
    b.set_tooltip_text(Some(&app.name()));
    let id = app.id().map(|s| s.to_string()).unwrap_or_default();
    let info = app.clone();
    b.connect_clicked(move |_| {
        super::menu::spawn_app(&super::menu::launch_cmd(&info));
        crate::menu::close_current();
    });
    let click = gtk4::GestureClick::new();
    click.set_button(gtk4::gdk::BUTTON_SECONDARY);
    {
        let b = b.clone();
        let id = id.clone();
        let fav = fav.clone();
        click.connect_released(move |_, _, _, _| fav_popover(&b.clone().upcast(), &id, &fav));
    }
    b.add_controller(click);

    wire_drag_source(&b, &id, fav);

    // One drop target carrying both jobs — insertion on drop and
    // edge highlight while hovering. Two DropTarget controllers on
    // the same widget would fight over the same events, so the
    // before/after halves logic lives here exactly once.
    let target = gtk4::DropTarget::new(glib::types::Type::STRING, gtk4::gdk::DragAction::COPY);
    {
        let bc = b.clone();
        target.connect_motion(move |_, _x, y| {
            let half = f64::from(bc.height()) / 2.0;
            if y >= half {
                bc.add_css_class("drop-after");
                bc.remove_css_class("drop-before");
            } else {
                bc.add_css_class("drop-before");
                bc.remove_css_class("drop-after");
            }
            gtk4::gdk::DragAction::COPY
        });
    }
    {
        let bc = b.clone();
        target.connect_leave(move |_| {
            bc.remove_css_class("drop-before");
            bc.remove_css_class("drop-after");
        });
    }
    {
        let (bc, target_id, fav) = (b.clone(), id.clone(), fav.clone());
        target.connect_drop(move |_, value, _x, y| {
            bc.remove_css_class("drop-before");
            bc.remove_css_class("drop-after");
            if let Ok(dragged) = value.get::<String>() {
                let half = f64::from(bc.height()) / 2.0;
                fav.insert_relative(&dragged, &target_id, y >= half);
                true
            } else {
                false
            }
        });
    }
    b.add_controller(target);

    b.upcast()
}

/// Drop target for the favorites column background: dropping below
/// or beside the icons appends at the end of the list. Attached to
/// the scroll container so the whole strip height accepts drops.
pub fn wire_end_target<W: gtk4::prelude::IsA<gtk4::Widget>>(w: &W, fav: &FavState) {
    let fav = fav.clone();
    string_drop(w, move |dragged, _x, _y| fav.insert_at_end(dragged));
}

/// Add/remove popover anchored to an app row or a fav button.
/// The label follows the CURRENT membership at click time.
pub fn fav_popover(anchor: &gtk4::Widget, id: &str, fav: &FavState) {
    let pop = gtk4::Popover::new();
    pop.set_parent(anchor);
    let is_fav = fav.contains(id);
    let label = if is_fav {
        "Aus Favoriten entfernen"
    } else {
        "Zu Favoriten hinzufügen"
    };
    let btn = gtk4::Button::with_label(&crate::i18n::tr(label));
    btn.set_has_frame(false);
    btn.set_halign(gtk4::Align::Fill);
    {
        let (id, fav, p) = (id.to_string(), fav.clone(), pop.clone());
        btn.connect_clicked(move |_| {
            fav.toggle(&id, !is_fav);
            p.popdown();
        });
    }
    let bx = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    bx.append(&btn);
    pop.set_child(Some(&bx));
    pop.popup();
}
