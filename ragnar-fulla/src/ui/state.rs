// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Shared window state: the open archive, its entries, the current
//! in-archive location and the remembered password. One Rc object
//! every part of the UI reads — never global statics.

use crate::backend::entries::Entry;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// Everything the window knows about the open archive.
pub struct State {
    /// Path of the open archive file — None in the empty state.
    pub archive: RefCell<Option<PathBuf>>,
    /// Parsed entries of the current archive.
    pub entries: RefCell<Vec<Entry>>,
    /// Current in-archive folder ("" is the root).
    pub location: RefCell<String>,
    /// Password that opened this archive — reused for extract/test
    /// so the user is asked once per archive, never per action.
    pub password: RefCell<Option<String>>,
}

impl State {
    /// Fresh empty state.
    pub fn new() -> Rc<Self> {
        Rc::new(Self {
            archive: RefCell::new(None),
            entries: RefCell::new(Vec::new()),
            location: RefCell::new(String::new()),
            password: RefCell::new(None),
        })
    }
}
