// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-eye — the neighbour pre-decode cache.
//
// This is what makes the README promise true: workers decode the
// neighbours of the current image in the background and the result
// is KEPT here, so flipping Left/Right finds the next image already
// decoded and shows it instantly instead of decoding twice.
//
// The cache is byte-budgeted: decoded RGBA is four bytes per pixel,
// so uncapped caching of neighbours would multiply memory use on
// large directories. Entries are evicted oldest-first once the
// budget is exceeded; images larger than half the budget are never
// cached at all, because one monster would flush everything else.

use crate::decode::Decoded;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Total decoded bytes the cache may hold — 256 MiB of RGBA covers
/// roughly ten 24-megapixel photos or several hundred small ones.
pub const BYTE_BUDGET: usize = 256 * 1024 * 1024;

/// One image may occupy at most half the budget, or a single RAW
/// would evict every other neighbour on arrival.
pub const MAX_ENTRY: usize = BYTE_BUDGET / 2;

struct Entry {
    bytes: usize,
    decoded: Decoded,
}

pub struct PreCache {
    entries: HashMap<PathBuf, Entry>,
    /// Insertion order — the front is the oldest entry.
    order: VecDeque<PathBuf>,
    bytes: usize,
}

/// Shared handle: workers insert, the main loop takes. All access
/// is serialised by the mutex, and `Decoded` itself is `Send`.
pub type Shared = Arc<Mutex<PreCache>>;

impl PreCache {
    pub fn new_shared() -> Shared {
        Arc::new(Mutex::new(PreCache {
            entries: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
        }))
    }

    /// Insert a freshly decoded neighbour, evicting oldest-first
    /// until the budget holds. Re-inserting a path refreshes it.
    pub fn insert(&mut self, path: PathBuf, decoded: Decoded) {
        let bytes = decoded.rgba.len();
        if bytes > MAX_ENTRY {
            return; // monster images are decoded on demand
        }
        self.remove(&path);
        self.bytes += bytes;
        self.order.push_back(path.clone());
        self.entries.insert(path, Entry { bytes, decoded });
        while self.bytes > BYTE_BUDGET {
            let Some(oldest) = self.order.front().cloned() else { break };
            self.remove(&oldest);
        }
    }

    /// Take ownership of a cached decode — the entry moves into the
    /// main display, so the memory is handed over, not duplicated.
    /// The next preload round refills what flipping consumed.
    pub fn take(&mut self, path: &Path) -> Option<Decoded> {
        self.remove(path).map(|e| e.decoded)
    }

    /// Is this path already cached (avoids duplicate decode work)?
    pub fn contains(&self, path: &Path) -> bool {
        self.entries.contains_key(path)
    }

    fn remove(&mut self, path: &Path) -> Option<Entry> {
        let e = self.entries.remove(path)?;
        self.bytes -= e.bytes;
        self.order.retain(|p| p != path);
        Some(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(bytes: usize) -> Decoded {
        Decoded {
            width: 1,
            height: 1,
            rgba: vec![0u8; bytes],
        }
    }

    #[test]
    fn take_hands_over_ownership() {
        let c = PreCache::new_shared();
        c.lock().unwrap().insert(PathBuf::from("/a.png"), img(100));
        assert!(c.lock().unwrap().contains(Path::new("/a.png")));
        let taken = c.lock().unwrap().take(Path::new("/a.png"));
        assert!(taken.is_some());
        // taken means gone — a second take finds nothing
        assert!(c.lock().unwrap().take(Path::new("/a.png")).is_none());
    }

    #[test]
    fn evicts_oldest_when_over_budget() {
        let c = PreCache::new_shared();
        let third = BYTE_BUDGET / 3;
        c.lock().unwrap().insert(PathBuf::from("/1"), img(third));
        c.lock().unwrap().insert(PathBuf::from("/2"), img(third));
        c.lock().unwrap().insert(PathBuf::from("/3"), img(third));
        // total = budget exactly; one more entry must evict /1
        c.lock().unwrap().insert(PathBuf::from("/4"), img(third));
        assert!(!c.lock().unwrap().contains(Path::new("/1")));
        assert!(c.lock().unwrap().contains(Path::new("/4")));
    }

    #[test]
    fn monsters_are_never_cached() {
        let c = PreCache::new_shared();
        c.lock()
            .unwrap()
            .insert(PathBuf::from("/big"), img(MAX_ENTRY + 1));
        assert!(!c.lock().unwrap().contains(Path::new("/big")));
    }
}
