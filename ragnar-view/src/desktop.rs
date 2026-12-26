// Copyright (C) Jörg Schröder
//! The desktop surface: a bottom layer-shell window covering the
//! main monitor, carrying the icons on a free-position canvas.

use crate::items::SortBy;
use crate::layout::{self, Arrange, Geo, Positions};
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The desktop window. Owns the icon canvas, positions and menus.
pub struct Surface {
    pub window: gtk4::ApplicationWindow,
    pub(crate) fixed: gtk4::Fixed,
    pub(crate) settings: Option<gio::Settings>,
    /// Connector of the monitor this surface covers (`HDMI-A-1` …);
    /// also the key of its section in the shared layout.
    pub(crate) conn: String,
    /// The primary output claims every unassigned item.
    pub(crate) primary: bool,
    pub(crate) geo: Cell<Geo>,
    /// All monitors' icon positions: conn → item id → position.
    /// Shared between surfaces — an id in one section is what makes
    /// an icon belong to that monitor.
    pub(crate) shared: Rc<RefCell<std::collections::BTreeMap<String, Positions>>>,
    /// Every surface of the app (self included) for cross-monitor
    /// drags and connected-output checks.
    peers: std::rc::Weak<RefCell<Vec<Rc<Surface>>>>,
    /// Ids of the icons currently shown, in display order.
    pub(crate) shown: RefCell<Vec<String>>,
    /// Item id → its widget on this canvas.
    pub(crate) widgets: RefCell<std::collections::HashMap<String, gtk4::Widget>>,
    /// Item id → the item itself, for drag payloads and menus.
    pub(crate) items_map: RefCell<std::collections::HashMap<String, crate::items::Item>>,
    pub(crate) selected: RefCell<Option<gtk4::Widget>>,
    pub(crate) pending: Cell<bool>,
    /// Ids of all selected icons (rubber-band selection).
    pub(crate) sel: RefCell<std::collections::HashSet<String>>,
    /// Rubber band: (widget, anchor point) while dragging it out.
    pub(crate) rubber: RefCell<Option<(gtk4::Widget, (f64, f64))>>,
}

const PANEL_SCHEMA: &str = "org.lieraos.ragnar.panel";
const PRIMARY_KEY: &str = "primary-monitor-list";

/// The panel settings, if the schema is installed (Settings::new
/// would abort the process otherwise).
fn panel_settings() -> Option<gio::Settings> {
    gio::SettingsSchemaSource::default()?.lookup(PANEL_SCHEMA, true)?;
    Some(gio::Settings::new(PANEL_SCHEMA))
}

/// The user's primary monitor: the connector stored by
/// ragnar-display-svc in `primary-monitor-list`. Falls back to the
/// first output when unset or unplugged.
pub(crate) fn main_monitor() -> Option<gtk4::gdk::Monitor> {
    let ms = gtk4::gdk::Display::default()?.monitors();
    let wanted = panel_settings().and_then(|s| s.strv(PRIMARY_KEY).first().map(|c| c.to_string()));
    (0..ms.n_items())
        .filter_map(|i| ms.item(i).and_downcast::<gtk4::gdk::Monitor>())
        .find(|m| wanted.is_some() && m.connector().map(|c| c.to_string()) == wanted)
        .or_else(|| ms.item(0).and_downcast::<gtk4::gdk::Monitor>())
}

impl Surface {
    /// A desktop surface covering `mon`. `primary` marks the main
    /// output; `shared` is every monitor's layout map and `peers`
    /// the live surface list (used for cross-monitor drags).
    pub fn new(
        app: &libadwaita::Application,
        mon: &gtk4::gdk::Monitor,
        primary: bool,
        shared: Rc<RefCell<std::collections::BTreeMap<String, Positions>>>,
        peers: std::rc::Weak<RefCell<Vec<Rc<Surface>>>>,
    ) -> Rc<Self> {
        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .decorated(false)
            .build();
        // Bottom layer, all edges anchored → fullscreen under
        // everything on this monitor.
        window.init_layer_shell();
        window.set_layer(Layer::Bottom);
        for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(e, true);
        }
        window.set_keyboard_mode(KeyboardMode::OnDemand);
        window.set_monitor(Some(mon));
        window.add_css_class("desktop-surface");

        let conn = mon.connector().map(|c| c.to_string()).unwrap_or_default();
        let g = mon.geometry();
        let fixed = gtk4::Fixed::new();
        // Must always render a pixel: an empty canvas commits no
        // buffer — the surface becomes un-hittable and its last
        // frame lingers as a ghost on monitors without icons.
        fixed.add_css_class("desktop-menu-canvas");
        window.set_child(Some(&fixed));
        let s = Rc::new(Self {
            window: window.clone(),
            fixed,
            settings: crate::prefs::settings(),
            conn,
            primary,
            geo: Cell::new(Geo {
                w: g.width(),
                h: g.height(),
            }),
            shared,
            peers,
            shown: RefCell::new(Vec::new()),
            widgets: RefCell::new(std::collections::HashMap::new()),
            items_map: RefCell::new(std::collections::HashMap::new()),
            selected: RefCell::new(None),
            pending: Cell::new(false),
            sel: RefCell::new(std::collections::HashSet::new()),
            rubber: RefCell::new(None),
        });
        s.install_gestures();
        s.install_actions();
        crate::dnd::install_drop_target(&s);
        s.watch();
        s
    }

    /// Bare-desktop clicks: clear selection, right-click opens the
    /// background menu; any press dismisses open dialogs.
    fn install_gestures(self: &Rc<Self>) {
        let bg = gtk4::GestureClick::new();
        bg.set_button(0);
        let s = self.clone();
        bg.connect_released(move |g, _, x, y| {
            // A finished drag ends here — the release can land off
            // the icon, so the icon's own release may never fire.
            if s.end_rubber(x, y) {
                return;
            }
            if s.over_icon(x, y) {
                return;
            }
            s.clear_selection();
            if g.current_button() == 3 {
                crate::menu::background(&s, &s.window, x, y);
            }
        });
        self.window.add_controller(bg);
        // Pointer motion in window coordinates — the drag math works
        // on a stable frame, unlike GestureDrag whose offsets live
        // in the (moving) widget's coordinate space.
        let motion = gtk4::EventControllerMotion::new();
        let s2 = self.clone();
        motion.connect_motion(move |_, x, y| {
            if s2.rubber_active() {
                s2.update_rubber(x, y);
            }
        });
        self.window.add_controller(motion);
        // Any-button press handling: a drag's release can be
        // swallowed when buttons are combined (mouse events share
        // one event sequence), so the band must not depend on the
        // release alone — every press arriving mid-drag finalizes
        // the selection where the pointer stands. Without this the
        // band outlives its gesture and strands on the desktop.
        let press = gtk4::GestureClick::new();
        press.set_button(0);
        let s3 = self.clone();
        press.connect_pressed(move |g, _, x, y| {
            if s3.rubber_active() {
                s3.end_rubber(x, y);
                return;
            }
            if g.current_button() == 1 && !s3.over_icon(x, y) {
                s3.begin_rubber(x, y);
            }
        });
        self.window.add_controller(press);
        // Capture phase, never claims: dialogs close on desktop clicks.
        let dismiss = gtk4::GestureClick::new();
        dismiss.set_button(0);
        dismiss.set_propagation_phase(gtk4::PropagationPhase::Capture);
        dismiss.connect_pressed(|_, _, _, _| crate::dialogs::close_all());
        self.window.add_controller(dismiss);
    }

    /// Settings-backed menu actions (`desk.arrange`, `desk.sort-by`):
    /// radio items in the menus read and write the keys directly.
    /// Menu surfaces on other monitors need the same group.
    pub(crate) fn desk_group(&self) -> Option<gio::SimpleActionGroup> {
        let cfg = self.settings.as_ref()?;
        let group = gio::SimpleActionGroup::new();
        for key in ["arrange", "sort-by"] {
            group.add_action(&cfg.create_action(key));
        }
        Some(group)
    }

    fn install_actions(&self) {
        if let Some(group) = self.desk_group() {
            self.window.insert_action_group("desk", Some(&group));
        }
    }

    /// True when the point (window coordinates) is over an icon.
    pub(crate) fn over_icon(&self, x: f64, y: f64) -> bool {
        let mut w = self.window.pick(x, y, gtk4::PickFlags::DEFAULT);
        while let Some(cur) = w {
            if cur.has_css_class("desktop-icon") {
                return true;
            }
            w = cur.parent();
        }
        false
    }

    pub(crate) fn geo(&self) -> Geo {
        self.geo.get()
    }

    pub(crate) fn arrange(&self) -> Arrange {
        self.settings
            .as_ref()
            .map_or(Arrange::Grid, |s| Arrange::from_key(&s.string("arrange")))
    }

    pub(crate) fn sort(&self) -> SortBy {
        self.settings
            .as_ref()
            .map_or(SortBy::Name, |s| SortBy::from_key(&s.string("sort-by")))
    }

    /// Every live surface (self included).
    pub(crate) fn all_surfaces(&self) -> Vec<Rc<Surface>> {
        self.peers
            .upgrade()
            .map(|l| l.borrow().clone())
            .unwrap_or_default()
    }

    /// Connector ids of every currently attached monitor.
    pub(crate) fn connected(&self) -> std::collections::HashSet<String> {
        let mut c: std::collections::HashSet<String> =
            self.all_surfaces().iter().map(|s| s.conn.clone()).collect();
        c.insert(self.conn.clone());
        c
    }

    /// Pixel spot a drop at `raw` resolves to on this monitor.
    fn drop_spot(&self, raw: (i32, i32)) -> (i32, i32) {
        let others: Vec<(i32, i32)> = {
            let all = self.shared.borrow();
            let mine = all.get(&self.conn);
            self.shown
                .borrow()
                .iter()
                .filter_map(|i| mine.and_then(|m| m.get(i)).copied())
                .collect()
        };
        layout::resolve_drop(self.geo(), self.arrange(), raw, &others)
    }

    /// A drop on this monitor: assign the item to this output's
    /// section (removing it from any other) and persist it.
    pub(crate) fn drop_icon(&self, id: &str, raw: (i32, i32)) -> (i32, i32) {
        let spot = self.drop_spot(raw);
        layout::assign(&mut self.shared.borrow_mut(), &self.conn, id, spot);
        spot
    }

    /// An item was renamed: its remembered position follows it in
    /// whichever monitor's section it lives.
    pub(crate) fn rename_position(&self, old: &str, new: &str) {
        let mut all = self.shared.borrow_mut();
        let home = all
            .iter()
            .find_map(|(c, p)| p.get(old).map(|pos| (c.clone(), *pos)));
        if let Some((c, pos)) = home {
            let p = all.get_mut(&c).expect("section exists");
            p.remove(old);
            p.insert(new.to_string(), pos);
            layout::save(&c, p);
        }
    }

    /// An item is gone: drop its remembered position everywhere.
    pub(crate) fn forget_position(&self, id: &str) {
        let mut all = self.shared.borrow_mut();
        for (c, p) in all.iter_mut() {
            if p.remove(id).is_some() {
                layout::save(c, p);
            }
        }
    }

    /// My section of the shared layout.
    pub(crate) fn positions_of(&self) -> Positions {
        self.shared
            .borrow()
            .get(&self.conn)
            .cloned()
            .unwrap_or_default()
    }

    /// The widget showing icon `id` on this canvas.
    pub(crate) fn icon_of(&self, id: &str) -> Option<gtk4::Widget> {
        self.widgets.borrow().get(id).cloned()
    }

    /// Drop all icon highlights.
    pub(crate) fn clear_selection(&self) {
        self.selected.replace(None);
        for id in self.sel.borrow_mut().drain() {
            if let Some(w) = self.icon_of(&id) {
                w.remove_css_class("selected");
            }
        }
    }

    /// Highlight exactly one icon.
    pub(crate) fn select(&self, w: &gtk4::Widget) {
        self.clear_selection();
        w.add_css_class("selected");
        if let Some(id) = self.id_of(w) {
            self.sel.borrow_mut().insert(id);
        }
    }

    /// The item behind `id`, when this canvas shows it.
    pub(crate) fn item_of(&self, id: &str) -> Option<crate::items::Item> {
        self.items_map.borrow().get(id).cloned()
    }

    /// The item id of an icon widget on this canvas.
    fn id_of(&self, w: &gtk4::Widget) -> Option<String> {
        self.widgets
            .borrow()
            .iter()
            .find(|(_, v)| *v == w)
            .map(|(k, _)| k.clone())
    }
}
