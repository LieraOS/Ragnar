// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! The archive entry model: what one row inside an archive is.
//! Plain data, no IO — the list parser produces these, the tree
//! builder and the UI consume them.

/// One entry inside an archive.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Full path within the archive, exactly as stored.
    pub path: String,
    /// True for directory entries (7z reports Folder = +).
    pub is_dir: bool,
    /// Uncompressed size in bytes.
    pub size: u64,
    /// Compressed size in bytes — zero for directories and for
    /// formats that do not report it per entry.
    pub packed: u64,
    /// Modification time as 7z prints it, empty when unknown.
    pub modified: String,
    /// Entry content is encrypted.
    pub encrypted: bool,
    /// Compression method 7z reports (Store, LZMA2, Deflate …).
    pub method: String,
}

/// The filename portion for display — everything after the last
/// slash, or the whole path when there is none.
pub fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The parent directory portion within the archive — "" for root.
pub fn parent(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind(['/', '\\']) {
        Some(i) => &trimmed[..i],
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basename_and_parent() {
        assert_eq!(basename("a/b/c.txt"), "c.txt");
        assert_eq!(parent("a/b/c.txt"), "a/b");
        assert_eq!(parent("c.txt"), "");
        assert_eq!(basename("c.txt"), "c.txt");
    }
}
