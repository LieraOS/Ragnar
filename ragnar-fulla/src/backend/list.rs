// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Archive content listing: runs `7z l -slt` and parses the
//! technical listing. The output format was measured against the
//! installed 7-Zip 26.x — entries separated by blank lines, one
//! `Key = value` pair per line, `Folder = +` marking directories.
//! An encrypted-header archive fails with a password error, which
//! surfaces as its own honest outcome so the UI can ask.

use super::entries::Entry;
use std::path::Path;
use std::process::{Command, Stdio};

/// Why a listing could not be produced.
#[derive(Debug)]
pub enum ListError {
    /// The archive needs a password even to see its contents
    /// (7z encrypted headers).
    PasswordRequired,
    /// A password was given and rejected.
    WrongPassword,
    /// Anything else — corrupt file, unsupported format, no 7z.
    Failed(String),
}

/// List all entries of `archive`, optionally with a password.
/// The tar family goes to GNU tar — 7z cannot descend into a
/// compressed tar stream in one pass and would report nothing
/// but a nameless blob. Everything else stays with 7z.
pub fn list_archive(archive: &Path, password: Option<&str>) -> Result<Vec<Entry>, ListError> {
    use super::format::{from_name, Format};
    if matches!(
        from_name(&archive.to_string_lossy()),
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz
    ) {
        return list_tar(archive);
    }
    let mut cmd = Command::new("7z");
    cmd.arg("l").arg("-slt").arg("-sccUTF-8");
    if let Some(pw) = password {
        cmd.arg(format!("-p{pw}"));
    } else {
        // Never prompt on a tty — there is none behind a GUI.
        cmd.arg("-p");
    }
    let out = cmd
        .arg(archive)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| ListError::Failed(format!("7z: {e}")))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();

    if !out.status.success() || stdout.contains("ERROR") || stderr.contains("ERROR") {
        let blob = format!("{stdout}{stderr}").to_lowercase();
        if blob.contains("wrong password") {
            return Err(ListError::WrongPassword);
        }
        if blob.contains("password") || blob.contains("encrypted") {
            return Err(ListError::PasswordRequired);
        }
        return Err(ListError::Failed(
            stderr.lines().next().unwrap_or("unknown error").to_string(),
        ));
    }
    Ok(parse_slt(&stdout))
}

/// Parse the -slt body: everything after the `----------` divider,
/// records separated by blank lines. Public for tests.
pub fn parse_slt(output: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut cur: Option<Entry> = None;
    let mut in_body = false;
    for line in output.lines() {
        if line.starts_with("----------") {
            in_body = true;
            continue;
        }
        if !in_body {
            continue;
        }
        if line.trim().is_empty() {
            if let Some(e) = cur.take() {
                entries.push(e);
            }
            continue;
        }
        let Some((key, value)) = line.split_once(" = ") else {
            continue;
        };
        match key {
            "Path" => {
                if let Some(e) = cur.take() {
                    entries.push(e);
                }
                cur = Some(Entry {
                    path: value.to_string(),
                    is_dir: false,
                    size: 0,
                    packed: 0,
                    modified: String::new(),
                    encrypted: false,
                    method: String::new(),
                });
            }
            "Folder" => {
                if let Some(e) = cur.as_mut() {
                    e.is_dir = value.trim() == "+";
                }
            }
            "Size" => {
                if let Some(e) = cur.as_mut() {
                    e.size = value.trim().parse().unwrap_or(0);
                }
            }
            "Packed Size" => {
                if let Some(e) = cur.as_mut() {
                    e.packed = value.trim().parse().unwrap_or(0);
                }
            }
            "Modified" => {
                if let Some(e) = cur.as_mut() {
                    e.modified = value.trim().split('.').next().unwrap_or("").to_string();
                }
            }
            "Encrypted" => {
                if let Some(e) = cur.as_mut() {
                    e.encrypted = value.trim() == "+";
                }
            }
            "Method" => {
                if let Some(e) = cur.as_mut() {
                    e.method = value.trim().to_string();
                }
            }
            _ => {}
        }
    }
    if let Some(e) = cur {
        entries.push(e);
    }
    entries
}


/// List a tar-family archive through GNU tar. Compression is
/// auto-detected on read — no -z/-j/-J needed. Verbose output
/// gives perms, owner, size, date, time and the name as the
/// remainder of the line, spaces preserved.
fn list_tar(archive: &Path) -> Result<Vec<Entry>, ListError> {
    let out = Command::new("tar")
        .arg("-tvf")
        .arg(archive)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| ListError::Failed(format!("tar: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        return Err(ListError::Failed(
            stderr.lines().next().unwrap_or("tar error").to_string(),
        ));
    }
    Ok(parse_tar_verbose(&String::from_utf8_lossy(&out.stdout)))
}

/// Parse `tar -tv` output line by line — each line feeds the
/// robust single-line parser below. Public for tests.
pub fn parse_tar_verbose(text: &str) -> Vec<Entry> {
    text.lines().filter_map(parse_tar_line).collect()
}

/// One robust line parser: fixed whitespace-separated columns,
/// the name is everything after the fifth column — never split.
fn parse_tar_line(line: &str) -> Option<Entry> {
    let mut idx = 0usize;
    let bytes = line.as_bytes();
    // Five whitespace-separated columns to skip/collect: perms,
    // owner, size, date, time — then the name begins.
    let mut fields: Vec<&str> = Vec::new();
    while fields.len() < 5 {
        // skip leading whitespace
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        let start = idx;
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if start == idx {
            return None;
        }
        fields.push(&line[start..idx]);
    }
    // skip whitespace before the name
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    let name = line[idx..].trim_end().to_string();
    if name.is_empty() {
        return None;
    }
    let is_dir = fields[0].starts_with('d');
    let size: u64 = fields[2].parse().unwrap_or(0);
    let modified = format!("{} {}", fields[3], fields[4]);
    Some(Entry {
        path: name,
        is_dir,
        size: if is_dir { 0 } else { size },
        packed: 0,
        modified,
        encrypted: false,
        method: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "
Listing archive: test.zip

--
Path = test.zip
Type = zip
Physical Size = 430

----------
Path = sub
Folder = +
Size = 0
Packed Size = 0
Modified = 2026-12-07 16:53:01.4102049
Method = Store

Path = sub/zwei.txt
Folder = -
Size = 13
Packed Size = 9
Modified = 2026-12-07 16:53:01.4102049
Encrypted = -
Method = Deflate

Path = secret.txt
Folder = -
Size = 100
Packed Size = 88
Encrypted = +
Method = AES-256
";

    #[test]
    fn parses_measured_format() {
        let entries = parse_slt(SAMPLE);
        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].path, "sub");
        assert!(!entries[1].is_dir);
        assert_eq!(entries[1].size, 13);
        assert_eq!(entries[1].packed, 9);
        assert!(entries[2].encrypted);
        assert_eq!(entries[2].method, "AES-256");
        // Fractional seconds are trimmed for display.
        assert_eq!(entries[1].modified, "2026-12-07 16:53:01");
    }

    #[test]
    fn tar_verbose_parses_measured_lines() {
        // Real output shape measured against GNU tar on this system.
        let sample = "drwxrwxr-x liera/liera       0 2026-12-07 20:16 tartest/\n\
                      -rw-rw-r-- liera/liera       5 2026-12-07 20:16 tartest/eins.txt\n\
                      -rw-rw-r-- liera/liera       0 2026-12-07 20:17 tartest/mi t space.txt\n";
        let entries = parse_tar_verbose(sample);
        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].path, "tartest/");
        assert!(!entries[1].is_dir);
        assert_eq!(entries[1].size, 5);
        // Spaces in filenames survive — the name is the rest of
        // the line, never a split victim.
        assert_eq!(entries[2].path, "tartest/mi t space.txt");
        assert_eq!(entries[1].modified, "2026-12-07 20:16");
    }
}
