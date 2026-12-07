// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Extraction worker: runs 7z on a thread, streams progress back
//! over a channel, honours cancellation by killing the child. The
//! UI never touches processes — it consumes Progress messages and
//! one terminal Finished.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;

/// What the worker reports back to the UI.
#[derive(Debug)]
pub enum Progress {
    /// Fraction done, current entry if printed.
    Update(u8, Option<String>),
    /// Terminal state — exactly one per job, success or the honest
    /// failure text. Cancelled jobs report as failure text; the UI
    /// knows whether it asked.
    Finished(Result<(), String>),
}

/// How existing files are treated — maps to 7z overwrite switches.
#[derive(Debug, Clone, Copy)]
pub enum Overwrite {
    /// -aoa: overwrite silently.
    Overwrite,
    /// -aos: skip existing.
    Skip,
    /// -aou: auto-rename the extracted file.
    Rename,
}

/// Kill a child tree best-effort — cancellation is a courtesy, not
/// a transaction.
pub fn kill_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Extract `archive` into `dest`. When `members` is non-empty only
/// those paths are extracted. Reports through `tx`; when the
/// returned receiver's sibling cancel flag is set the child dies.
pub fn run_extract(
    archive: PathBuf,
    dest: PathBuf,
    members: Vec<String>,
    password: Option<String>,
    overwrite: Overwrite,
    tx: Sender<Progress>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    std::thread::spawn(move || {
        // The tar family extracts through tar itself — 7z would
        // unpack the compressed stream into a bare .tar file and
        // stop, never touching the real content.
        use super::format::{from_name, Format};
        if matches!(
            from_name(&archive.to_string_lossy()),
            Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz
        ) {
            let mut cmd = Command::new("tar");
            cmd.arg("-xvf").arg(&archive);
            cmd.arg("-C").arg(&dest);
            for m in &members {
                cmd.arg(m);
            }
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            supervise(cmd.spawn(), tx, cancel);
            return;
        }
        let mut cmd = Command::new("7z");
        cmd.arg("x").arg("-bsp1").arg("-y").arg("-sccUTF-8");
        cmd.arg(match overwrite {
            Overwrite::Overwrite => "-aoa",
            Overwrite::Skip => "-aos",
            Overwrite::Rename => "-aou",
        });
        cmd.arg(format!("-o{}", dest.display()));
        match &password {
            Some(pw) => cmd.arg(format!("-p{pw}")),
            None => cmd.arg("-p"),
        };
        cmd.arg(&archive);
        for m in &members {
            cmd.arg(m);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        supervise(cmd.spawn(), tx, cancel);
    });
}

/// Shared supervisor: read the child's output, forward progress,
/// honour cancellation, emit the terminal message. Used by every
/// worker kind — extract, create, test, update.
pub fn supervise(
    spawned: std::io::Result<Child>,
    tx: Sender<Progress>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(Progress::Finished(Err(format!("spawn: {e}"))));
            return;
        }
    };
    let mut out = child.stdout.take().expect("piped");
    let mut err = child.stderr.take().expect("piped");
    // stderr trickles in parallel — read it on its own thread.
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err.read_to_end(&mut buf);
        buf
    });
    let mut blob = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            kill_child(&mut child);
            let _ = tx.send(Progress::Finished(Err("cancelled".into())));
            return;
        }
        match out.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                blob.extend_from_slice(&chunk[..n]);
                let _ = tx.send(Progress::Update(
                    crate::backend::progress::latest_percent(&blob).unwrap_or(0),
                    crate::backend::progress::current_file(&blob),
                ));
            }
            Err(_) => break,
        }
    }
    let status = child.wait();
    let errbuf = err_handle.join().unwrap_or_default();
    match status {
        Ok(s) if s.success() => {
            let _ = tx.send(Progress::Finished(Ok(())));
        }
        _ => {
            let text = String::from_utf8_lossy(&errbuf);
            let msg = text
                .lines()
                .find(|l| l.contains("ERROR") || l.contains("error"))
                .or_else(|| text.lines().last())
                .unwrap_or("7z failed")
                .to_string();
            let _ = tx.send(Progress::Finished(Err(msg)));
        }
    }
}
