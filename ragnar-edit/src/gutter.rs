//! Ragnar Edit — GPL-3.0-or-later, Copyright (C) 2026 Jörg Schröder
//!
//! Line-number gutter. GTK's TextView has no margin API of its
//! own, so the gutter is a small drawing surface sitting outside
//! the scrolled window, kept in lockstep with the view through
//! the vertical adjustment and the buffer's change signals.
//! Only the visible lines are measured and painted — a ten-thousand
//! line file costs exactly as much as a ten-line one.

use gtk4::prelude::*;
use std::rc::Rc;

/// Build the gutter for `view` living inside `scrolled`, honouring
/// the editor font, and wire every redraw trigger. The returned
/// widget is hidden or shown to switch line numbers on and off.
pub fn new(view: &gtk4::TextView, scrolled: &gtk4::ScrolledWindow) -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::new();
    area.set_content_width(46);
    area.set_vexpand(true);

    // The paint routine: walk the visible lines only, convert
    // buffer coordinates into widget coordinates, right-align the
    // numbers in the editor's own font.
    {
        let view = view.clone();
        area.set_draw_func(move |_area, cr, w, h| {
            let buf = view.buffer();
            if buf.line_count() < 1 {
                return;
            }
            let vadj_scroll = {
                // The scrolled window's vertical position is the
                // truth; widget coordinates of the view shift with it.
                let rect = view.visible_rect();
                rect.y()
            };
            // Find the first line touching the visible top.
            let (_, by) = view.window_to_buffer_coords(
                gtk4::TextWindowType::Widget,
                0,
                vadj_scroll,
            );
            let Some(mut iter) = view.iter_at_location(0, by.max(0)) else {
                return;
            };
            // Step back to the real start of that line.
            iter.set_line_offset(0);
            let layout = view.create_pango_layout(None::<&str>);
            let ctx = view.pango_context();
            let _ = ctx;
            cr.set_source_rgba(0.5, 0.5, 0.5, 0.75);
            loop {
                let (ly, lh) = view.line_yrange(&iter);
                let (_, wy) =
                    view.buffer_to_window_coords(gtk4::TextWindowType::Widget, 0, ly);
                if wy > h {
                    break;
                }
                let num = format!("{}", iter.line() + 1);
                layout.set_text(&num);
                let (tw, th) = layout.pixel_size();
                // Vertically centred in the line's own height —
                // wrapped lines stay honest because line_yrange
                // reports the full visual height.
                let ty = wy as f64 + (lh as f64 - th as f64).max(0.0) / 2.0;
                cr.move_to((w - 8) as f64 - tw as f64, ty);
                pangocairo::functions::show_layout(cr, &layout);
                if !iter.forward_line() {
                    break;
                }
            }
        });
    }

    // Redraw triggers: scrolling, content changes, cursor motion
    // (a cursor on a wrapped line changes heights — rare but real).
    let redraw = {
        let area = area.clone();
        Rc::new(move || area.queue_draw())
    };
    {
        let r = redraw.clone();
        scrolled
            .vadjustment()
            .connect_value_changed(move |_| r());
    }
    {
        let r = redraw.clone();
        view.buffer().connect_changed(move |_| r());
    }

    area
}
