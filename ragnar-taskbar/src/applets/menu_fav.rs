// Copyright (C) Jörg Schröder
// Start-menu favorites column — an icon-only app strip left of the
// category column, plus the shared right-click "add/remove favorite"
// popover used by every app row in the menu. Membership lives in
// menu.ini ([favorites] list); the column rebuilds itself on every
// change and hides entirely when nothing resolves.
use gtk4::gio;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Shared favorites state — cloned into every row/button handler.
/// `col`/`wrap` get linked once the column widget exists (attach).
#[derive(Clone)]
pub struct FavState {
    ids: Rc<RefCell<Vec<String>>>,
    all: Rc<Vec<gio::AppInfo>>,
    col: Rc<RefCell<Option<gtk4::Box>>>,
    wrap: Rc<RefCell<Option<gtk4::Widget>>>,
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
        let mut cfg = crate::menucfg::load();
        cfg.favorites = self.ids.borrow().clone();
        crate::menucfg::save(&cfg);
        self.refresh();
    }

    /// Whether the desktop id is currently a favorite.
    pub fn contains(&self, id: &str) -> bool {
        self.ids.borrow().iter().any(|x| x == id)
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

/// One icon-only favorite button — click launches, right-click
/// offers the add/remove popover (remove, since it is a favorite).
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
    let info = app.clone();
    b.connect_clicked(move |_| {
        super::menu::spawn_app(&super::menu::launch_cmd(&info));
        crate::menu::close_current();
    });
    let click = gtk4::GestureClick::new();
    click.set_button(gtk4::gdk::BUTTON_SECONDARY);
    {
        let b = b.clone();
        let id = app.id().map(|s| s.to_string()).unwrap_or_default();
        let fav = fav.clone();
        click.connect_released(move |_, _, _, _| fav_popover(&b.clone().upcast(), &id, &fav));
    }
    b.add_controller(click);
    b.upcast()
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
