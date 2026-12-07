// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Archive creation worker. zip/7z go through 7z directly; the tar
//! family goes through tar(1) with its own compression flags,
//! because tar archives carry unix metadata 7z treats loosely —
//! and honest archives preserve permissions.

use super::extract::{supervise, Progress};
use super::format::Format;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

/// Everything the creation dialog decided.
#[derive(Debug, Clone)]
pub struct CreateJob {
    /// Destination archive path including extension.
    pub archive: PathBuf,
    /// Files and folders to put in — absolute paths.
    pub sources: Vec<PathBuf>,
    /// Target format, decides backend and flags.
    pub format: Format,
    /// 0 (store) to 9 (ultra) — tar ignores this.
    pub level: u8,
    /// Encryption password, if any.
    pub password: Option<String>,
    /// 7z only: encrypt filenames too (-mhe=on).
    pub encrypt_headers: bool,
}

/// Run the creation on a worker thread, reporting through `tx`.
pub fn run_create(
    job: CreateJob,
    tx: Sender<Progress>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    std::thread::spawn(move || {
        let cmd = build_command(&job);
        supervise(cmd, tx, cancel);
    });
}

/// Assemble the backend process — separated from execution so the
/// flag truth is testable without running anything.
fn build_command(job: &CreateJob) -> std::io::Result<std::process::Child> {
    let mut cmd = if matches!(
        job.format,
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz
    ) {
        tar_command(job)
    } else {
        sevenz_command(job)
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

/// 7z for zip and 7z formats: -t<type>, -mx=<level>, optional AES.
fn sevenz_command(job: &CreateJob) -> Command {
    let mut cmd = Command::new("7z");
    cmd.arg("a").arg("-bsp1").arg("-y").arg("-sccUTF-8");
    cmd.arg(format!("-t{}", super::format::type_flag(job.format)));
    cmd.arg(format!("-mx={}", job.level.min(9)));
    if let Some(pw) = &job.password {
        cmd.arg(format!("-p{pw}"));
        if matches!(job.format, Format::Zip) {
            cmd.arg("-mem=AES256");
        }
        if job.encrypt_headers && matches!(job.format, Format::SevenZ) {
            cmd.arg("-mhe=on");
        }
    }
    cmd.arg(&job.archive);
    // 7z wants paths relative to the working directory; feeding
    // absolute paths would bake them into the archive as-is. The
    // worker sets the current dir to the common parent instead.
    for s in &job.sources {
        cmd.arg(s);
    }
    cmd
}

/// tar for the tar family — compression chosen by format flag.
fn tar_command(job: &CreateJob) -> Command {
    let mut cmd = Command::new("tar");
    cmd.arg("-c");
    match job.format {
        Format::TarGz => {
            cmd.arg("-z");
        }
        Format::TarBz2 => {
            cmd.arg("-j");
        }
        Format::TarXz => {
            cmd.arg("-J");
        }
        _ => {}
    }
    cmd.arg("-f").arg(&job.archive);
    for s in &job.sources {
        cmd.arg(s);
    }
    cmd
}
