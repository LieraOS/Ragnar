// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Backend layer: everything that talks to the archive tools.
//! No GTK in here — the worker threads run this code, the UI only
//! consumes results. Commands are built against the measured
//! behaviour of 7-Zip on this system, never against assumptions.

pub mod create;
pub mod entries;
pub mod extract;
pub mod format;
pub mod list;
pub mod progress;
pub mod test_archive;
pub mod update;
