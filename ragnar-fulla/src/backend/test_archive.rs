// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Integrity test: `7z t` decompresses every member in memory and
//! verifies checksums without writing anything to disk.

use super::extract::{supervise, Progress};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

/// Test the archive, reporting through `tx` like every worker.
pub fn run_test(
    archive: PathBuf,
    password: Option<String>,
    tx: Sender<Progress>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    std::thread::spawn(move || {
        // tar carries no per-entry checksums — its integrity truth
        // is the compressed stream itself. Reading every entry to
        // the end is the strongest verification tar can give.
        use super::format::{from_name, Format};
        if matches!(
            from_name(&archive.to_string_lossy()),
            Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz
        ) {
            let mut cmd = Command::new("tar");
            cmd.arg("-tf").arg(&archive);
            let spawned = cmd
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();
            supervise(spawned, tx, cancel);
            return;
        }
        let mut cmd = Command::new("7z");
        cmd.arg("t").arg("-bsp1").arg("-y").arg("-sccUTF-8");
        match &password {
            Some(pw) => cmd.arg(format!("-p{pw}")),
            None => cmd.arg("-p"),
        };
        cmd.arg(&archive);
        let spawned = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        supervise(spawned, tx, cancel);
    });
}
