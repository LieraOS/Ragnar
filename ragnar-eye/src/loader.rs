// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-eye — the decode pipeline: loading, preloading, saving.
//
// do_load starts decode work (or finds it ready in the precache),
// dir_files lists a directory's images, preload_neighbors keeps
// flipping instant, save_as exports the filtered buffer.

use crate::{decode, state::State};
use gtk4::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;

/// Build the raw loader closure: cache first, worker thread second.
pub fn make_loader(state: &Rc<State>, status: &gtk4::Label) -> Rc<dyn Fn(PathBuf)> {
    let state = state.clone();
    let status = status.clone();
    Rc::new(move |p: PathBuf| {
        *state.current.borrow_mut() = p.clone();
        let gen = state.gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let tx = state.tx.clone();
        // Cache hit: the neighbour was pre-decoded — show it through
        // the same channel path, no decode work at all.
        if let Some(d) = state.cache.lock().unwrap().take(&p) {
            if tx.try_send((gen, p.clone(), Ok(d))).is_ok() {
                return;
            }
        }
        status.set_text(&format!("{}…", crate::i18n::tr("Lade")));
        let gen_arc = state.gen.clone();
        std::thread::spawn(move || {
            if gen_arc.load(std::sync::atomic::Ordering::SeqCst) != gen {
                return;
            }
            // Panic shield: a decoder that panics (the psd crate does,
            // on zip-compressed files) must surface as a proper error
            // — never as a dead thread and an eternal "loading" state.
            let ps = p.to_string_lossy().to_string();
            let res = match std::panic::catch_unwind(move || decode::decode(&ps)) {
                Ok(r) => r,
                Err(_) => Err("Decoder abgestürzt — Format kaputt oder unvollständig".into()),
            };
            let _ = tx.send((gen, p, res));
        });
    })
}

/// All supported image files in `dir`, sorted.
pub fn dir_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && decode::supported_extensions()
                            .contains(&decode::ext_of(&p.to_string_lossy()).as_str())
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Decode the immediate neighbors of `path` in the background so
/// Left/Right navigation feels instant.
pub fn preload_neighbors(state: &Rc<State>, path: &std::path::Path) {
    let files = state.dir_files.borrow().clone();
    let Some(idx) = files.iter().position(|p| p == path) else {
        return;
    };
    for delta in [-1isize, 1, 2] {
        if let Some(p) = files.get((idx as isize + delta) as usize).cloned() {
            // Already waiting in the cache — don't decode twice.
            if state.cache.lock().unwrap().contains(&p) {
                continue;
            }
            let gen = state.gen.load(std::sync::atomic::Ordering::SeqCst);
            let gen_arc = state.gen.clone();
            let cache = state.cache.clone();
            std::thread::spawn(move || {
                if gen_arc.load(std::sync::atomic::Ordering::SeqCst) != gen {
                    return;
                }
                if let Ok(d) = decode::decode(&p.to_string_lossy()) {
                    // Only keep the result if the user is still on the
                    // same image — rapid flipping drops stale work.
                    if gen_arc.load(std::sync::atomic::Ordering::SeqCst) == gen {
                        cache.lock().unwrap().insert(p, d);
                    }
                }
            });
        }
    }
}

/// Write the filtered buffer out through FileDialog — always PNG.
/// `then` receives whether the save actually happened.
pub fn save_as(win: &gtk4::ApplicationWindow, state: &Rc<State>, then: impl Fn(bool) + 'static) {
    let Some(img) = state.decoded.borrow().clone() else {
        then(false);
        return;
    };
    let stem = state
        .current
        .borrow()
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("bild")
        .to_string();
    let dlg = gtk4::FileDialog::builder()
        .initial_name(format!("{stem}-bearbeitet.png"))
        .build();
    dlg.save(Some(win), gtk4::gio::Cancellable::NONE, move |res| {
        let ok = res
            .ok()
            .and_then(|f| f.path())
            .and_then(|p| {
                image::RgbaImage::from_raw(img.width, img.height, img.rgba.clone())
                    .and_then(|i| i.save(&p).ok())
            })
            .is_some();
        then(ok);
    });
}
