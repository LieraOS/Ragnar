//! Bench 3: what exactly freezes — raw buffer inserts as the
//! document grows, or the view's layout work on top?
use gtk4::prelude::*;

fn main() {
    gtk4::init().expect("gtk init");
    let text = String::from_utf8_lossy(&std::fs::read("/home/liera/Dokumente/gross.txt").unwrap()).into_owned();

    // how does the cost of one 1MB insert evolve as the buffer grows?
    let buf = gtk4::TextBuffer::new(None);
    let step = 8 * 1024 * 1024usize; // preload in 8MB bites, silent
    let mut pos = 0usize;
    let mut marks = Vec::new();
    while pos < text.len() {
        let end = (pos + step).min(text.len());
        let mut it = buf.end_iter();
        buf.insert(&mut it, &text[pos..end]);
        pos = end;
        marks.push(pos);
    }
    eprintln!("[bench] preload komplett (ungekrüppelt): ok");

    // now measure: insert small slices at various fill levels in a FRESH
    // buffer — the progressive loader's reality.
    for fill in [10usize, 50, 100, 160] {
        let buf2 = gtk4::TextBuffer::new(None);
        let preload = fill * 1024 * 1024;
        let mut it = buf2.end_iter();
        buf2.insert(&mut it, &text[..preload]);
        // single 1MB insert at this fill level — measure five, take worst
        let mut worst = std::time::Duration::ZERO;
        for i in 0..5 {
            let off = preload + i * 1024 * 1024;
            let t = std::time::Instant::now();
            let mut it2 = buf2.end_iter();
            buf2.insert(&mut it2, &text[off..off + 1024 * 1024]);
            worst = worst.max(t.elapsed());
        }
        eprintln!("[bench] 1MB-insert bei {}MB füllstand, worst: {:?}", fill, worst);
    }
}
