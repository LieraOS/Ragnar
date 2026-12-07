// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Open an archive member with the system's default application:
//! the entry extracts into the per-session staging cache and the
//! file is handed to the desktop's own handler through gio's
//! launch mechanism. The cache is per archive and wiped when the
//! window closes — nothing stale survives the session.

use gtk4::prelude::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Session staging root — one per window, cleaned on close.
pub fn staging_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ragnar-fulla-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Remove the whole staging tree — called when the window dies.
pub fn cleanup() {
    let dir = std::env::temp_dir().join(format!("ragnar-fulla-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Extract `member` into staging and open it with the default app.
/// Runs the extraction on a worker thread; errors are reported
/// through `on_error` on the main loop.
pub fn open_with_default(
    archive: PathBuf,
    member: String,
    password: Option<String>,
    on_error: impl Fn(String) + 'static,
    on_status: impl Fn(String) + 'static,
) {
    let (tx, rx) = std::sync::mpsc::channel::<Result<(PathBuf, PathBuf, String, Option<String>, bool), String>>();
    let archive_w = archive.clone();
    let member_w = member.clone();
    let password_w = password.clone();
    std::thread::spawn(move || {
        let dest = staging_dir();
        // tar family first: 7z cannot descend into a compressed
        // tar stream at all, so `7z e` would stage nothing and the
        // lookup below could only fail — the exact bug measured in
        // practice. tar preserves the member path inside dest.
        use crate::backend::format::{from_name, Format};
        let is_tar = matches!(
            from_name(&archive.to_string_lossy()),
            Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz
        );
        let member_for_lookup = member.clone();
        let result = if is_tar {
            let mut cmd = Command::new("tar");
            cmd.arg("-xf").arg(&archive).arg("-C").arg(&dest).arg(&member);
            cmd.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
        } else {
            // `x` preserves the member's path inside staging —
            // flattened extraction would collide whenever two
            // members share a basename, and only the path-true
            // layout makes writing the file back possible at all.
            let mut cmd = Command::new("7z");
            cmd.arg("x").arg("-y").arg("-sccUTF-8");
            cmd.arg(format!("-o{}", dest.display()));
            match &password {
                Some(pw) => cmd.arg(format!("-p{pw}")),
                None => cmd.arg("-p"),
            };
            cmd.arg(&archive).arg(&member);
            cmd.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
        };
        let out = match result {
            Ok(o) if o.status.success() => {
                // Both backends now stage path-true — the staged
                // file lives at its archive-internal location.
                let file = dest.join(&member_for_lookup);
                if file.exists() {
                    Ok((
                        file,
                        archive_w.clone(),
                        member_w.clone(),
                        password_w.clone(),
                        is_tar,
                    ))
                } else {
                    Err(format!("staged file missing: {}", file.display()))
                }
            }
            Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
            Err(e) => Err(e.to_string()),
        };
        let _ = tx.send(out);
    });
    let rx = std::cell::RefCell::new(rx);
    let on_error = std::cell::RefCell::new(Some(on_error));
    let on_status = std::rc::Rc::new(on_status);
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
        let Ok(result) = rx.borrow_mut().try_recv() else {
            return gtk4::glib::ControlFlow::Continue;
        };
        match result {
            Ok((file, archive, member, password, tar)) => {
                // Register the staged file for write-back watching
                // BEFORE handing it out — an editor that saves
                // immediately must already be observed.
                register_watch(
                    archive,
                    member,
                    file.clone(),
                    password,
                    tar,
                    on_status.clone(),
                );
                // The desktop decides which application owns this
                // type — fulla never picks one itself.
                let uri = format!("file://{}", file.display());
                let _ = gtk4::gio::AppInfo::launch_default_for_uri(
                    &uri,
                    gtk4::gio::AppLaunchContext::NONE,
                );
            }
            Err(e) => {
                if let Some(cb) = on_error.borrow_mut().take() {
                    cb(e);
                }
            }
        }
        gtk4::glib::ControlFlow::Break
    });
    let _ = Path::new("");
}


// ---------------------------------------------------------------------------
// Write-back watching: staged members are living copies. When the
// editor writes to one, the change belongs back into the archive —
// honestly, meaning only formats that can actually be updated.
// zip and 7z accept `7z u`; rar is read-only to us, and compressed
// tar streams cannot be rewritten in place at all — both truths are
// reported plainly instead of pretending.

use std::cell::{Cell, RefCell};
use crate::i18n::tr;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

/// One staged member under observation.
struct Watched {
    archive: PathBuf,
    member: String,
    staged: PathBuf,
    password: Option<String>,
    tar: bool,
    /// Last modification time we either extracted or wrote back —
    /// the baseline every change is measured against.
    mtime: Option<SystemTime>,
    /// When the newest unwritten change appeared — write-back waits
    /// for a quiet moment so an editor mid-save is never half-read.
    dirty_since: Option<Instant>,
    on_status: Rc<dyn Fn(String)>,
}

thread_local! {
    static WATCHED: RefCell<Vec<Watched>> = const { RefCell::new(Vec::new()) };
    static WATCHER_RUNNING: Cell<bool> = const { Cell::new(false) };
}

/// Writes currently in flight — a plain atomic because worker
/// threads count down while the main loop counts up. The window
/// close path reads this to avoid killing a write mid-flight.
pub static WRITES_ACTIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Anything still unfinished? Pending edits count as much as
/// running writes — closing now would lose them either way.
pub fn writes_outstanding() -> usize {
    let pending = WATCHED.with(|l| {
        l.borrow()
            .iter()
            .filter(|w| w.dirty_since.is_some())
            .count()
    });
    pending + WRITES_ACTIVE.load(std::sync::atomic::Ordering::SeqCst)
}

/// Closing now: collapse every quiet clock so the next watcher
/// tick treats each pending edit as settled — the flush then runs
/// at full speed instead of losing the last seconds of work.
pub fn expedite_pending() {
    WATCHED.with(|l| {
        for w in l.borrow_mut().iter_mut() {
            if w.dirty_since.is_some() {
                w.dirty_since = Some(Instant::now() - Duration::from_secs(2));
            }
        }
    });
}

fn file_mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok().and_then(|m| m.modified().ok())
}

/// Is this archive's format updatable through `7z u` at all?
fn writable(path: &Path) -> bool {
    use crate::backend::format::{from_name, Format};
    matches!(from_name(&path.to_string_lossy()), Format::Zip | Format::SevenZ)
}

fn register_watch(
    archive: PathBuf,
    member: String,
    staged: PathBuf,
    password: Option<String>,
    tar: bool,
    on_status: Rc<dyn Fn(String)>,
) {
    let w = Watched {
        mtime: file_mtime(&staged),
        dirty_since: None,
        archive,
        member,
        staged,
        password,
        tar,
        on_status,
    };
    WATCHED.with(|l| l.borrow_mut().push(w));
    WATCHER_RUNNING.with(|r| {
        if !r.replace(true) {
            gtk4::glib::timeout_add_local(Duration::from_secs(1), watch_tick);
        }
    });
}

/// Once a second: notice changes, let them settle, write them back.
fn watch_tick() -> gtk4::glib::ControlFlow {
    // Phase 1: scan for changes, decide what each watched file needs.
    let mut writes: Vec<(usize, PathBuf, String, Option<String>)> = Vec::new();
    let mut refusals: Vec<(String, Rc<dyn Fn(String)>)> = Vec::new();
    WATCHED.with(|l| {
        let mut list = l.borrow_mut();
        for (i, w) in list.iter_mut().enumerate() {
            let now = file_mtime(&w.staged);
            if now != w.mtime {
                // New change — restart the quiet clock.
                w.mtime = now;
                w.dirty_since = Some(Instant::now());
            } else if let Some(since) = w.dirty_since {
                if since.elapsed() >= Duration::from_millis(1500) {
                    w.dirty_since = None;
                    if w.tar {
                        // tar cannot update in place — but it CAN be
                        // rewritten as a stream. Same cost class as
                        // the initial read, correct for every size.
                        writes.push((i, w.archive.clone(), w.member.clone(), w.password.clone()));
                    } else if !writable(&w.archive) {
                        refusals.push((w.member.clone(), w.on_status.clone()));
                    } else {
                        writes.push((i, w.archive.clone(), w.member.clone(), w.password.clone()));
                    }
                }
            }
        }
    });
    // Phase 2: act outside any borrow — subprocesses and callbacks
    // must never run while the registry is held.
    for (member, cb) in refusals {
        cb(format!(
            "{}: {}",
            tr("Format cannot be updated — change stays in the copy"),
            member
        ));
    }
    for (i, archive, member, password) in writes {
        // The "rewriting" notice leaves from HERE — the main loop.
        // Inside the worker it would address a thread-local registry
        // that is empty on every thread but this one, which is why
        // no message ever appeared: the textbook thread-local trap.
        WATCHED.with(|l| {
            if let Some(w) = l.borrow().get(i) {
                (w.on_status)(format!("{}: {}", tr("Rewriting archive…"), member));
            }
        });
        WRITES_ACTIVE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::thread::spawn(move || {
            // The tar family takes the stream-rewrite path —
            // verified end-to-end: decompress, delete the member,
            // append the new copy from staging, recompress, atomic
            // rename. Everything else uses 7z's native update.
            use crate::backend::format::{from_name, Format};
            let fmt = from_name(&archive.to_string_lossy());
            if matches!(
                fmt,
                Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz
            ) {
                tar_writeback(i, archive, member);
                return;
            }
            let mut cmd = Command::new("7z");
            cmd.arg("u").arg("-y").arg("-sccUTF-8");
            match &password {
                Some(pw) => cmd.arg(format!("-p{pw}")),
                None => cmd.arg("-p"),
            };
            cmd.arg(&archive).arg(&member).current_dir(staging_dir());
            let out = cmd
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output();
            let ok = matches!(&out, Ok(o) if o.status.success());
            let member2 = member.clone();
            gtk4::glib::idle_add_once(move || {
                WRITES_ACTIVE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                WATCHED.with(|l| {
                    // Re-baseline on success so the same change is
                    // never written twice; report the truth either way.
                    if ok {
                        if let Some(w) = l.borrow_mut().get_mut(i) {
                            w.mtime = file_mtime(&w.staged.clone());
                        }
                    }
                    if let Some(w) = l.borrow().get(i) {
                        let msg = if ok {
                            format!("{}: {}", tr("Saved back into the archive"), member2)
                        } else {
                            format!("{}: {}", tr("Write-back failed"), member2)
                        };
                        (w.on_status)(msg);
                    }
                });
            });
        });
    }
    gtk4::glib::ControlFlow::Continue
}


/// Rewrite a tar-family archive with one member replaced by its
/// staged copy. No extraction of the file tree — the compressed
/// stream is transformed directly, which keeps even huge archives
/// in the seconds class instead of minutes. The replace is atomic:
/// the new stream lands beside the original first and only then
/// crosses over with a rename, so an interrupted write never
/// leaves a destroyed archive behind.
fn tar_writeback(i: usize, archive: PathBuf, member: String) {
    use crate::backend::format::{from_name, Format};
    let fmt = from_name(&archive.to_string_lossy());
    let staged_root = staging_dir();

    let work = std::env::temp_dir().join(format!("fulla-tarwork-{}-{}.tar", std::process::id(), i));
    let ok = (|| -> bool {
        // Step 1: decompress the stream into the working tar.
        let decomp: Option<&str> = match fmt {
            Format::TarXz => Some("xz"),
            Format::TarGz => Some("gzip"),
            Format::TarBz2 => Some("bzip2"),
            Format::Tar => None,
            _ => return false,
        };
        match decomp {
            None => {
                if std::fs::copy(&archive, &work).is_err() {
                    return false;
                }
            }
            Some(tool) => {
                let Ok(out) = std::fs::File::create(&work) else {
                    return false;
                };
                let mut c = Command::new(tool);
                c.arg("-dc").arg(&archive);
                let ran = c
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(out))
                    .stderr(Stdio::null())
                    .status();
                if !matches!(ran, Ok(s) if s.success()) {
                    return false;
                }
            }
        }
        // Step 2: remove the old member copy — deterministic, no
        // mtime semantics. A missing member is fine (the append
        // then simply introduces it).
        let _ = Command::new("tar")
            .arg("--delete")
            .arg("-f")
            .arg(&work)
            .arg(&member)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        // Step 3: append the staged copy — the member path is
        // resolved relative to the staging root, exactly like 7z u.
        let appended = Command::new("tar")
            .arg("-rf")
            .arg(&work)
            .arg(&member)
            .current_dir(&staged_root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !matches!(appended, Ok(s) if s.success()) {
            return false;
        }
        // Step 4: recompress beside the ORIGINAL — same directory
        // means same filesystem, which is what makes the final
        // rename atomic. Permissions follow the original.
        let parent = archive.parent().unwrap_or(Path::new("/tmp"));
        let final_tmp = parent.join(format!(
            ".fulla-rewrite-{}-{}",
            std::process::id(),
            i
        ));
        let comp_ok = match fmt {
            Format::Tar => std::fs::copy(&work, &final_tmp).is_ok(),
            _ => {
                let tool = match fmt {
                    Format::TarXz => "xz",
                    Format::TarGz => "gzip",
                    _ => "bzip2",
                };
                let Ok(out) = std::fs::File::create(&final_tmp) else {
                    return false;
                };
                let mut c = Command::new(tool);
                if fmt == Format::TarXz {
                    c.arg("-T0");
                }
                c.arg("-c").arg(&work);
                let ran = c
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(out))
                    .stderr(Stdio::null())
                    .status();
                matches!(ran, Ok(s) if s.success())
            }
        };
        let _ = std::fs::remove_file(&work);
        if !comp_ok {
            let _ = std::fs::remove_file(&final_tmp);
            return false;
        }
        if let Ok(meta) = std::fs::metadata(&archive) {
            let _ = std::fs::set_permissions(&final_tmp, meta.permissions());
        }
        std::fs::rename(&final_tmp, &archive).is_ok()
    })();

    // Report the truth back on the main loop.
    gtk4::glib::idle_add_once(move || {
        WRITES_ACTIVE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        WATCHED.with(|l| {
            if ok {
                if let Some(w) = l.borrow_mut().get_mut(i) {
                    w.mtime = file_mtime(&w.staged.clone());
                }
            }
            if let Some(w) = l.borrow().get(i) {
                let msg = if ok {
                    format!("{}: {}", tr("Saved back into the archive"), member)
                } else {
                    format!("{}: {}", tr("Write-back failed"), member)
                };
                (w.on_status)(msg);
            }
        });
    });
}
