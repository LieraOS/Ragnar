// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Modify existing archives: add entries (7z u) and remove entries
//! (7z d). Only meaningful for zip/7z — the format matrix keeps
//! these paths unreachable for tar, because rewriting compressed
//! tars in place is not something tar does.

use super::extract::{supervise, Progress};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

/// Add files to the archive — same worker shape as everything else.
pub fn run_add(
    archive: PathBuf,
    files: Vec<PathBuf>,
    password: Option<String>,
    tx: Sender<Progress>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut cmd = Command::new("7z");
        cmd.arg("u").arg("-bsp1").arg("-y").arg("-sccUTF-8");
        match &password {
            Some(pw) => cmd.arg(format!("-p{pw}")),
            None => cmd.arg("-p"),
        };
        cmd.arg(&archive);
        for f in &files {
            cmd.arg(f);
        }
        let spawned = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        supervise(spawned, tx, cancel);
    });
}

/// Remove entries from the archive — paths within the archive.
pub fn run_delete(
    archive: PathBuf,
    members: Vec<String>,
    password: Option<String>,
    tx: Sender<Progress>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut cmd = Command::new("7z");
        cmd.arg("d").arg("-bsp1").arg("-y").arg("-sccUTF-8");
        match &password {
            Some(pw) => cmd.arg(format!("-p{pw}")),
            None => cmd.arg("-p"),
        };
        cmd.arg(&archive);
        for m in &members {
            cmd.arg(m);
        }
        let spawned = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        supervise(spawned, tx, cancel);
    });
}
