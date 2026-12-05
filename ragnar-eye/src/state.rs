// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-eye — the shared per-image state.
//
// Every callback in the window, the actions and the loader needs
// the same handful of endpoints; they live here exactly once.

use crate::{decode, precache};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;

/// Shared per-image state that callbacks need.
pub struct State {
    pub current: RefCell<PathBuf>,
    /// Working buffer and untouched original share one allocation
    /// through Rc until a filter actually diverges them — before,
    /// every image lived in memory twice the moment it loaded.
    pub decoded: RefCell<Option<Rc<decode::Decoded>>>,
    pub orig: RefCell<Option<Rc<decode::Decoded>>>,
    pub dir_files: RefCell<Vec<PathBuf>>,
    pub rx: RefCell<mpsc::Receiver<(u64, PathBuf, Result<decode::Decoded, String>)>>,
    pub tx: mpsc::SyncSender<(u64, PathBuf, Result<decode::Decoded, String>)>,
    pub gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Neighbour pre-decode cache — flipping finds the image ready.
    pub cache: precache::Shared,
    /// Unsaved filter edits — drives the save prompt.
    pub dirty: std::cell::Cell<bool>,
}

impl State {
    /// Fresh state wired to a new decode channel pair.
    pub fn new(start: &Option<PathBuf>) -> Rc<State> {
        let (tx, rx) = mpsc::sync_channel(8);
        Rc::new(State {
            current: RefCell::new(
                start.clone().unwrap_or_else(|| std::path::PathBuf::from(".")),
            ),
            decoded: RefCell::new(None),
            orig: RefCell::new(None),
            dir_files: RefCell::new(Vec::new()),
            rx: RefCell::new(rx),
            tx,
            gen: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            cache: precache::PreCache::new_shared(),
            dirty: std::cell::Cell::new(false),
        })
    }
}
