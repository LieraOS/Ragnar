//! Ragnar Edit — GPL-3.0-or-later, Copyright (C) 2026 Jörg Schröder
//!
//! One editor tab: scrolled GtkTextView, undo/redo operation stack
//! (GTK4's TextBuffer has no built-in undo), dirty tracking and a
//! syntax highlighter applied to the whole buffer.

use gtk4::prelude::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// One recorded buffer mutation, enough to undo and redo it.
#[derive(Clone)]
struct Op {
    offset: i32,
    text: String,
    inserted: bool,
}

pub struct Editor {
    /// The tab-page child: gutter plus scrolled view side by side.
    pub root: gtk4::Box,
    pub scrolled: gtk4::ScrolledWindow,
    pub gutter: gtk4::DrawingArea,
    pub view: gtk4::TextView,
    pub path: RefCell<Option<PathBuf>>,
    pub dirty: Rc<RefCell<bool>>,
    /// A tab being filled asynchronously counts as taken — without
    /// this, three files opened at once race for the same fresh tab.
    pub reserved: RefCell<bool>,
    /// True when the content was extracted from rtf/pdf rather than
    /// loaded losslessly — saving must not silently destroy the
    /// formatted original, so the first save becomes a save-as.
    pub imported: RefCell<bool>,
    undo: RefCell<Vec<Op>>,
    redo: RefCell<Vec<Op>>,
    /// Guards against recording ops triggered by undo/redo itself.
    applying: Rc<RefCell<bool>>,
    /// Coalesces consecutive single-direction edits into one step.
    last_inserted: RefCell<Option<bool>>,
    /// Undo depth at the last save — None for never-saved documents.
    /// The dirty star is honest when this matches the live depth.
    pub saved_depth: RefCell<Option<usize>>,
    pub on_dirty: Rc<RefCell<Box<dyn Fn()>>>,
    pub on_cursor: Rc<RefCell<Box<dyn Fn()>>>,
    /// Fires once per file URI dropped onto the view.
    pub on_drop_file: Rc<RefCell<Box<dyn Fn(PathBuf)>>>,
}

pub fn new(font: &str, wrap: bool, line_numbers_visible: bool) -> Rc<Editor> {
    let view = gtk4::TextView::new();
    view.set_monospace(true);
    view.set_wrap_mode(if wrap {
        gtk4::WrapMode::Word
    } else {
        gtk4::WrapMode::None
    });
    view.set_left_margin(8);
    view.set_top_margin(6);
    let scrolled = gtk4::ScrolledWindow::new();
    scrolled.set_hexpand(true);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&view));
    let gutter = crate::gutter::new(&view, &scrolled);
    gutter.set_visible(line_numbers_visible);
    let root = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    root.append(&gutter);
    root.append(&scrolled);

    let ed = Rc::new(Editor {
        root,
        scrolled,
        gutter,
        view: view.clone(),
        path: RefCell::new(None),
        dirty: Rc::new(RefCell::new(false)),
        reserved: RefCell::new(false),
        imported: RefCell::new(false),
        undo: RefCell::new(Vec::new()),
        redo: RefCell::new(Vec::new()),
        applying: Rc::new(RefCell::new(false)),
        last_inserted: RefCell::new(None),
        saved_depth: RefCell::new(None),
        on_dirty: Rc::new(RefCell::new(Box::new(|| {}))),
        on_cursor: Rc::new(RefCell::new(Box::new(|| {}))),
        on_drop_file: Rc::new(RefCell::new(Box::new(|_| {}))),
    });

    view.add_css_class("ragnar-edit-view");
    let _ = font; // applied via CSS provider in main

    // Record insertions for the undo stack.
    {
        let ed2 = ed.clone();
        view.buffer().connect_insert_text(move |buf, pos, text| {
            if *ed2.applying.borrow() {
                return;
            }
            // Drag & drop of files inserts "file://…" lines through the
            // TextView's built-in handler — intercept them and open the
            // files instead of pasting the URI into the document.
            if let Some(files) = uri_files(text) {
                glib::signal::signal_stop_emission_by_name(buf, "insert-text");
                for p in files {
                    (ed2.on_drop_file.borrow())(p);
                }
                return;
            }
            let offset = pos.offset();
            let ins = Some(true);
            // The undo borrow must end BEFORE mark_dirty runs —
            // mark_dirty borrows the same cell, and holding this
            // guard across the call panics on the second keystroke
            // of every chain. The merge decision is therefore a
            // plain bool produced inside a tight scope.
            let merged = if *ed2.last_inserted.borrow() == ins && !text.contains('\n') {
                let mut u = ed2.undo.borrow_mut();
                match u.last_mut() {
                    Some(op) if op.inserted && op.offset + op.text.chars().count() as i32 == offset => {
                        op.text.push_str(text);
                        true
                    }
                    _ => false,
                }
            } else {
                false
            };
            if merged {
                ed2.redo.borrow_mut().clear();
                mark_dirty(&ed2);
                return;
            }
            *ed2.last_inserted.borrow_mut() = ins;
            ed2.undo.borrow_mut().push(Op {
                offset,
                text: text.to_string(),
                inserted: true,
            });
            ed2.redo.borrow_mut().clear();
            let _ = buf;
            mark_dirty(&ed2);
        });
    }
    // Record deletions: grab the slice before it is removed.
    {
        let ed2 = ed.clone();
        view.buffer().connect_delete_range(move |buf, start, end| {
            if *ed2.applying.borrow() {
                return;
            }
            let txt = buf.text(start, end, true).to_string();
            let off = start.offset();
            // Same borrow discipline as the insert path: decide
            // inside the tight scope, act after it ends.
            let merged = if *ed2.last_inserted.borrow() == Some(false) && !txt.contains('\n') {
                let mut u = ed2.undo.borrow_mut();
                match u.last_mut() {
                    // Backspace chain: the new slice ends where the
                    // previous one began — prepend in reading order.
                    Some(op) if !op.inserted && off + txt.chars().count() as i32 == op.offset => {
                        let mut m = txt.clone();
                        m.push_str(&op.text);
                        op.text = m;
                        op.offset = off;
                        true
                    }
                    // Forward-delete chain: same start, append.
                    Some(op) if !op.inserted && off == op.offset => {
                        op.text.push_str(&txt);
                        true
                    }
                    _ => false,
                }
            } else {
                false
            };
            if merged {
                ed2.redo.borrow_mut().clear();
                mark_dirty(&ed2);
                return;
            }
            *ed2.last_inserted.borrow_mut() = Some(false);
            ed2.undo.borrow_mut().push(Op {
                offset: off,
                text: txt,
                inserted: false,
            });
            ed2.redo.borrow_mut().clear();
            mark_dirty(&ed2);
        });
    }
    {
        let ed2 = ed.clone();
        view.buffer().connect_mark_set(move |_, _, mark| {
            if mark.name().as_deref() == Some("insert") {
                (ed2.on_cursor.borrow())();
            }
        });
    }
    // Claim file drops on the view itself — otherwise the TextView's
    // built-in handler wins and inserts the URI as literal text.
    {
        let cb = ed.on_drop_file.clone();
        let d = gtk4::DropTarget::new(
            gtk4::gdk::FileList::static_type(),
            gtk4::gdk::DragAction::COPY,
        );

        d.connect_drop(move |_, v, _, _| {
            if let Ok(fl) = v.get::<gtk4::gdk::FileList>() {
                for f in fl.files() {
                    if let Some(p) = f.path() {
                        (cb.borrow())(p);
                    }
                }
                true
            } else {
                false
            }
        });
        view.add_controller(d);
        // second FileList target on the scroll frame so drops on
        // margins/gutter area are caught too
        let cb2 = ed.on_drop_file.clone();
        let d2 = gtk4::DropTarget::new(
            gtk4::gdk::FileList::static_type(),
            gtk4::gdk::DragAction::COPY,
        );
        d2.connect_drop(move |_, v, _, _| {
            if let Ok(fl) = v.get::<gtk4::gdk::FileList>() {
                for f in fl.files() {
                    if let Some(p) = f.path() {
                        (cb2.borrow())(p);
                    }
                }
                true
            } else {
                false
            }
        });
        ed.scrolled.add_controller(d2);
    }
    // text/uri-list fallback for sources that don't provide FileList
    {
        let cb = ed.on_drop_file.clone();
        let d = gtk4::DropTarget::new(glib::types::Type::STRING, gtk4::gdk::DragAction::COPY);
        d.connect_drop(move |_, v, _, _| {
            let Ok(s) = v.get::<String>() else {
                return false;
            };
            if let Some(files) = uri_files(&s) {
                for p in files {
                    (cb.borrow())(p);
                }
                true
            } else {
                false
            }
        });
        view.add_controller(d);
    }
    ed
}

/// Returns file paths when `text` is a URI list (every non-empty line
/// starts with file://) — the shape the DnD machinery inserts.
fn uri_files(text: &str) -> Option<Vec<PathBuf>> {
    let mut v = Vec::new();
    for l in text.lines() {
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        // file managers send either file:// URIs or raw absolute paths
        let p = if let Some(rest) = l.strip_prefix("file://") {
            PathBuf::from(percent_decode(rest))
        } else if l.starts_with('/') {
            PathBuf::from(l)
        } else {
            return None; // not a file drop — plain text
        };
        if p.exists() {
            v.push(p);
        } else {
            return None; // looks like text mentioning paths, not a drop
        }
    }
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn percent_decode(s: &str) -> String {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn mark_dirty(ed: &Rc<Editor>) {
    // The star is a derived truth, not a one-way latch: undoing
    // every edit back to the saved state clears it again.
    let now = match *ed.saved_depth.borrow() {
        Some(sd) => ed.undo.borrow().len() != sd,
        None => !ed.undo.borrow().is_empty(),
    };
    if now != *ed.dirty.borrow() {
        *ed.dirty.borrow_mut() = now;
        (ed.on_dirty.borrow())();
    }
}

pub fn set_text(ed: &Rc<Editor>, text: &str) {
    *ed.applying.borrow_mut() = true;
    ed.view.buffer().set_text(text);
    *ed.applying.borrow_mut() = false;
    ed.undo.borrow_mut().clear();
    ed.redo.borrow_mut().clear();
    *ed.dirty.borrow_mut() = false;
    *ed.saved_depth.borrow_mut() = Some(0);
    *ed.last_inserted.borrow_mut() = None;
}

/// Inserts at the end of the buffer without touching the undo
/// machinery — the streaming loader's only write path.
pub fn insert_stream(ed: &Rc<Editor>, text: &str) {
    *ed.applying.borrow_mut() = true;
    use gtk4::prelude::*;
        let buf = ed.view.buffer();
    let mut it = buf.end_iter();
    buf.insert(&mut it, text);
    *ed.applying.borrow_mut() = false;
}

/// The stream is complete: the document becomes honest — clean
/// undo history, savepoint at zero, dirty flag down.
pub fn finalize_load(ed: &Rc<Editor>) {
    ed.undo.borrow_mut().clear();
    ed.redo.borrow_mut().clear();
    *ed.saved_depth.borrow_mut() = Some(0);
    *ed.dirty.borrow_mut() = false;
}

/// Records the current undo depth as the savepoint and closes the
/// coalescing chain — saving must freeze the boundary so the depth
/// stays a truthful document-state identifier.
pub fn finalize_savepoint(ed: &Rc<Editor>) {
    *ed.last_inserted.borrow_mut() = None;
    *ed.saved_depth.borrow_mut() = Some(ed.undo.borrow().len());
}

/// Reverts `undo`-top and pushes it on the redo stack.
pub fn undo(ed: &Rc<Editor>) {
    apply(ed, true);
}
pub fn redo(ed: &Rc<Editor>) {
    apply(ed, false);
}

fn apply(ed: &Rc<Editor>, is_undo: bool) {
    let op = if is_undo {
        ed.undo.borrow_mut().pop()
    } else {
        ed.redo.borrow_mut().pop()
    };
    let Some(op) = op else { return };
    *ed.applying.borrow_mut() = true;
    use gtk4::prelude::*;
        let buf = ed.view.buffer();
    let inverse: Op;
    if op.inserted {
        if is_undo {
            // delete the inserted range
            let mut a = buf.iter_at_offset(op.offset);
            let mut b = buf.iter_at_offset(op.offset + op.text.chars().count() as i32);
            buf.delete(&mut a, &mut b);
            inverse = Op {
                inserted: false,
                ..op
            };
        } else {
            let mut it = buf.iter_at_offset(op.offset);
            buf.insert(&mut it, &op.text);
            inverse = op;
        }
    } else if is_undo {
        let mut it = buf.iter_at_offset(op.offset);
        buf.insert(&mut it, &op.text);
        inverse = Op {
            inserted: true,
            ..op
        };
    } else {
        let mut a = buf.iter_at_offset(op.offset);
        let mut b = buf.iter_at_offset(op.offset + op.text.chars().count() as i32);
        buf.delete(&mut a, &mut b);
        inverse = op;
    }
    *ed.applying.borrow_mut() = false;
    if is_undo {
        ed.redo.borrow_mut().push(inverse);
    } else {
        ed.undo.borrow_mut().push(inverse);
    }
    *ed.last_inserted.borrow_mut() = None;
    mark_dirty(ed);
}

/// Cursor position as 1-based (line, column) for the status bar.
pub fn cursor_line_col(ed: &Rc<Editor>) -> (i32, i32) {
    use gtk4::prelude::*;
        let buf = ed.view.buffer();
    let it = buf.iter_at_mark(&buf.get_insert());
    (it.line() + 1, it.line_offset() + 1)
}

#[cfg(test)]
mod tests {
    // Regression for the crash that killed typing: the second
    // keystroke of every chain took the undo-merge path while the
    // mutable undo borrow was still alive inside mark_dirty —
    // RefCell panicked instantly. This test types two characters
    // through the real buffer signals, exactly like a user does.
    #[test]
    fn second_keystroke_does_not_panic() {
        if gtk4::init().is_err() {
            return; // headless CI — the logic proof stands regardless
        }
        let ed = super::new("monospace 11", true, true);
        use gtk4::prelude::*;
        let buf = ed.view.buffer();
        let mut iter = buf.start_iter();
        buf.insert(&mut iter, "a");
        // The second insertion at the chain position is what used
        // to crash the whole application.
        buf.insert(&mut iter, "b");
        // Two chained keystrokes coalesce into one undo op.
        assert_eq!(ed.undo.borrow().len(), 1);
        assert_eq!(ed.undo.borrow()[0].text, "ab");
        // And the merge must not swallow the dirty truth.
        assert!(*ed.dirty.borrow());
    }
}
