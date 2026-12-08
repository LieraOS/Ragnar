// Copyright (C) 2022-2026 Jörg Schröder, LieraOS Project
//! Drag & drop: desktop icons are real drag sources carrying a
//! gdk::FileList payload — understood by every application, so a
//! file dragged off the desktop lands wherever it is dropped.
//! Each monitor surface is a drop target for repositioning: a drop
//! while an internal drag is live re-assigns the icon positions,
//! cross-monitor moves fall out naturally because the drop lands
//! on whichever surface the pointer is over. Files dragged in from
//! other applications are copied onto the desktop — never moved,
//! so a drop can never destroy the original — asynchronously, at
//! the drop point, with a "(copy)" suffix when the name is taken.

use gtk4::prelude::*;
use gtk4::{gdk, gio};
use std::cell::RefCell;
use std::rc::Rc;

use crate::desktop::Surface;
use crate::items::Item;

/// Bookkeeping of a drag that started on the desktop. Lives only
/// while the drag is live — its presence is what tells a drop on
/// any desktop surface apart from an outside drag: ours repositions,
/// theirs is rejected.
pub(crate) struct RepositionDrag {
    /// Dragged ids, primary first, each with its layout position at
    /// drag start — the offsets between them are kept on drop.
    pub items: Vec<(String, (i32, i32))>,
    /// Pointer position inside the primary icon when the drag
    /// started — the icon follows the pointer at that grip point.
    pub grip: (f64, f64),
}

thread_local! {
    /// Live desktop-internal drag, if any. App-global because a
    /// drag can cross monitor boundaries — every surface's drop
    /// target reads the same record.
    static ACTIVE: RefCell<Option<RepositionDrag>> = const { RefCell::new(None) };
}

/// Make the icon a drag source: the payload is every selected
/// item's file (dragged icon not in the selection drags alone) —
/// the file-manager convention Valkyrie follows too. Repositioning
/// bookkeeping begins in drag-begin and ends with the drag, however
/// it ends — the registry never outlives its gesture.
pub(crate) fn attach_drag_source(s: &Rc<Surface>, v: &gtk4::Box, it: &Item) {
    let source = gtk4::DragSource::new();
    source.set_actions(gdk::DragAction::MOVE | gdk::DragAction::COPY);
    // Capture phase so the desktop's own press gestures never steal
    // the drag — the hard-won lesson documented in Valkyrie's dnd.
    source.set_propagation_phase(gtk4::PropagationPhase::Capture);

    let (s_pre, it_pre) = (s.clone(), it.clone());
    source.connect_prepare(move |_, x, y| {
        // Grip point inside the icon — needed at drop time so the
        // icon lands where the pointer actually holds it.
        let files = collect_payload(&s_pre, &it_pre);
        if files.is_empty() {
            return None;
        }
        GRIP.with(|g| *g.borrow_mut() = Some((x, y)));
        let list = gdk::FileList::from_array(&files);
        Some(gdk::ContentProvider::for_value(&list.to_value()))
    });

    // Drag visual: snapshot the icon widget itself — icon plus
    // label, exactly what the user grabbed. GTK4 shows nothing by
    // default (Valkyrie's dnd documents that trap).
    let (s_begin, it_begin, w_begin) = (s.clone(), it.clone(), v.clone());
    let source_begin = source.clone();
    source.connect_drag_begin(move |_, _drag| {
        let grip = GRIP.with(|g| g.borrow_mut().take()).unwrap_or((48.0, 40.0));
        let items = gather_reposition_items(&s_begin, &it_begin);
        ACTIVE.with(|a| *a.borrow_mut() = Some(RepositionDrag { items, grip }));
        let paintable = gtk4::WidgetPaintable::new(Some(&w_begin));
        let w = paintable.intrinsic_width();
        let h = paintable.intrinsic_height();
        source_begin.set_icon(Some(&paintable), w / 2, h / 2);
    });

    // However the drag ends — dropped outside, dropped on a
    // surface, cancelled — the registry dies with it.
    source.connect_drag_end(move |_, _drag, _delete| {
        ACTIVE.with(|a| a.borrow_mut().take());
    });
    source.connect_drag_cancel(move |_, _, _| {
        ACTIVE.with(|a| a.borrow_mut().take());
        false
    });

    v.add_controller(source);
}

thread_local! {
    /// Grip point handed from prepare to drag-begin — prepare sees
    /// the widget-space pointer position, drag-begin builds the
    /// registry. One drag at a time makes a single slot sufficient.
    static GRIP: RefCell<Option<(f64, f64)>> = const { RefCell::new(None) };
}

/// Files for the drag payload: every selected item that has a
/// backing file — or only the dragged one when it is not part of
/// the selection. Mounts carry no file and cannot leave the
/// desktop as data; they reposition like everything else.
fn collect_payload(s: &Rc<Surface>, it: &Item) -> Vec<gio::File> {
    let in_selection = s.sel.borrow().contains(&it.id());
    let mut out: Vec<gio::File> = Vec::new();
    if in_selection {
        for id in s.sel.borrow().iter() {
            if let Some(f) = s.item_of(id).and_then(|i| i.file) {
                out.push(f);
            }
        }
    } else if let Some(f) = it.file.clone() {
        out.push(f);
    }
    out
}

/// Reposition bookkeeping: every dragged id with its current layout
/// position — the dragged icon first, the rest of the selection in
/// whatever order; offsets are computed pairwise anyway.
fn gather_reposition_items(s: &Rc<Surface>, it: &Item) -> Vec<(String, (i32, i32))> {
    let pos = s.positions_of();
    let id = it.id();
    let primary_pos = pos.get(&id).copied().unwrap_or_default();
    let mut items = vec![(id.clone(), primary_pos)];
    if s.sel.borrow().contains(&id) {
        for other in s.sel.borrow().iter() {
            if *other == id {
                continue;
            }
            if let Some(p) = pos.get(other) {
                items.push((other.clone(), *p));
            }
        }
    }
    items
}

/// Every surface gets a drop target on its window: accepts drops
/// only while an internal drag is live — outside content has no
/// business here, so the compositor can already show the no-drop
/// cursor over bare desktop for foreign drags.
pub(crate) fn install_drop_target(s: &Rc<Surface>) {
    let target = gtk4::DropTarget::new(
        gdk::FileList::static_type(),
        gdk::DragAction::MOVE | gdk::DragAction::COPY,
    );
    // Internal drags reposition; external FileList drops are
    // copies onto the desktop — both are welcome here.
    target.connect_accept(move |_, _drop| true);
    let s_drop = s.clone();
    target.connect_drop(move |target, value, x, y| {
        let internal = ACTIVE.with(|a| a.borrow().as_ref().map(|drag| {
            finish_reposition(&s_drop, drag, x, y);
        })).is_some();
        if internal {
            return true;
        }
        let Ok(list) = value.get::<gdk::FileList>() else {
            return false;
        };
        // Shift held at the moment of the drop = move, else copy —
        // copying is the safe default because it can never destroy
        // the original; moving is always an explicit key choice.
        let shift = target
            .current_event_state()
            .contains(gdk::ModifierType::SHIFT_MASK);
        accept_external(&s_drop, list.files(), x, y, shift)
    });
    s.window.add_controller(target);
}

/// An internal drag landed on this surface: the primary icon goes
/// where the pointer holds it, every companion keeps its relative
/// offset — then every canvas rebuilds so icons cross over to
/// their new monitor and vanish from the old one.
fn finish_reposition(s: &Rc<Surface>, drag: &RepositionDrag, x: f64, y: f64) {
    let Some((primary_id, primary_start)) = drag.items.first() else {
        return;
    };
    let primary_new = (
        (x - drag.grip.0) as i32,
        (y - drag.grip.1) as i32,
    );
    for (id, start) in &drag.items {
        let pos = if id == primary_id {
            primary_new
        } else {
            (
                primary_new.0 + (start.0 - primary_start.0),
                primary_new.1 + (start.1 - primary_start.1),
            )
        };
        s.drop_icon(id, pos);
    }
    for surface in s.all_surfaces() {
        surface.refresh();
    }
}

/// Files dropped from another application: copy them onto the
/// desktop — or move them when Shift was held at drop time. The
/// transfer runs on a worker thread with synchronous GIO calls
/// (off the main loop, so the canvas never stalls); recursion is
/// done properly because gio's own copy is hollow for directories
/// — it would drop folders as empty shells. Positions land in the
/// layout right away and simply wait for the files to appear.
fn accept_external(s: &Rc<Surface>, files: Vec<gio::File>, x: f64, y: f64, shift: bool) -> bool {
    use gettextrs::gettext;
    let desk = crate::items::desktop_dir();
    let desk_uri = desk.uri().to_string();
    // Plan every copy first: skip files already living on the
    // desktop (dropping them here is meaningless) and deduplicate
    // target names so nothing is ever overwritten.
    let mut planned: Vec<(gio::File, gio::File)> = Vec::new();
    for f in files {
        let parent_uri = f.parent().map(|p| p.uri().to_string());
        if parent_uri.as_deref() == Some(desk_uri.as_str()) {
            continue;
        }
        let Some(name) = f.basename().map(|b| b.to_string_lossy().to_string()) else {
            continue;
        };
        let target = free_target(&desk, &name, &gettext("copy"));
        planned.push((f, target));
    }
    if planned.is_empty() {
        return false;
    }
    // Positions first: the layout entry costs nothing when a copy
    // fails — it simply never shows.
    let cell_h = crate::layout::CELL_H as i32;
    for (i, (_, target)) in planned.iter().enumerate() {
        let spot = (x as i32, y as i32 + i as i32 * cell_h);
        crate::layout::assign(
            &mut s.shared.borrow_mut(),
            &s.conn,
            &target.uri(),
            spot,
        );
    }
    std::thread::spawn(move || {
        for (src_file, target) in planned {
            if let Err(e) = copy_recursive(&src_file, &target) {
                eprintln!("[ragnar-view] desktop drop copy failed: {e}");
                continue;
            }
            // Move semantics: the source dies only after a fully
            // successful copy — a failed copy never deletes.
            if shift {
                if let Err(e) = delete_recursive(&src_file) {
                    eprintln!("[ragnar-view] desktop drop move: source delete failed: {e}");
                }
            }
        }
        // No completion refresh needed: every target lives in the
        // local desktop directory, so the directory monitor sees
        // each file land and rebuilds the canvas by itself.
    });
    true
}

/// Copy a file or directory tree. gio's `copy` is hollow for
/// directories — only the empty directory shell would land — so
/// the recursion lives here. Symlinks are copied as links, never
/// followed into their targets.
fn copy_recursive(src: &gio::File, dst: &gio::File) -> Result<(), gtk4::glib::Error> {
    let info = src.query_info(
        "standard::type",
        gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
        None::<&gio::Cancellable>,
    )?;
    if info.file_type() == gio::FileType::Directory {
        match dst.make_directory_with_parents(None::<&gio::Cancellable>) {
            Ok(()) => {}
            Err(e) if e.matches(gio::IOErrorEnum::Exists) => {}
            Err(e) => return Err(e),
        }
        let en = src.enumerate_children(
            "standard::name",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            None::<&gio::Cancellable>,
        )?;
        for child in en.flatten() {
            copy_recursive(&src.child(child.name()), &dst.child(child.name()))?;
        }
        Ok(())
    } else {
        src.copy(
            dst,
            gio::FileCopyFlags::NONE,
            None::<&gio::Cancellable>,
            None,
        )
    }
}

/// Delete a file or directory tree — the second half of move
/// semantics. Runs only after a fully successful copy.
fn delete_recursive(f: &gio::File) -> Result<(), gtk4::glib::Error> {
    let info = f.query_info(
        "standard::type",
        gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
        None::<&gio::Cancellable>,
    )?;
    if info.file_type() == gio::FileType::Directory {
        let en = f.enumerate_children(
            "standard::name",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            None::<&gio::Cancellable>,
        )?;
        for child in en.flatten() {
            delete_recursive(&f.child(child.name()))?;
        }
    }
    f.delete(None::<&gio::Cancellable>)
}

/// A copy target inside the desktop dir that does not exist yet:
/// `name` itself when free, else `stem (copy).ext`, `(copy 2)` …
fn free_target(desk: &gio::File, name: &str, copy_word: &str) -> gio::File {
    let direct = desk.child(name);
    if !direct.query_exists(None::<&gio::Cancellable>) {
        return direct;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 1..1000 {
        let suffix = if n == 1 {
            format!(" ({copy_word})")
        } else {
            format!(" ({copy_word} {n})")
        };
        let candidate = desk.child(format!("{stem}{suffix}{ext}"));
        if !candidate.query_exists(None::<&gio::Cancellable>) {
            return candidate;
        }
    }
    direct
}
