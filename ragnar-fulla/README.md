# ragnar-fulla — FULLA

FULLA is the archive manager of the Ragnar desktop. It creates,
browses, verifies and extracts archives: zip, 7z, the tar family —
and everything 7-Zip can read (rar, iso, cab and the long tail of
read-only formats). It is a standalone component: no foreign
archive front-end is installed or needed anywhere on the system.

## Features

- **Browsing without extraction** — archives open like documents:
  folder tree sidebar, column view (name, size, packed, modified),
  implicit zip directories synthesized from entry paths
- **Open with the system application** — double-clicking an entry
  stages it into a per-session cache and hands it to the desktop's
  default handler; the cache is wiped when the window closes
- **Extraction** — whole archive or selected entries, destination
  picker, conflict handling (overwrite / skip / keep both),
  progress window with working cancellation
- **Creation** — zip, 7z, tar.gz, tar.xz; compression level;
  AES encryption, including filename encryption for 7z
  (capability-honest: controls disable themselves for formats
  that cannot do what they would promise)
- **Archive modification** — add files (picker or drag and drop
  onto the window), delete entries, always re-reading the archive
  truth after mutation instead of trusting assumptions; files
  dropped onto an empty window open the creation dialog with those
  files instead, the archive name suggested from the first one
- **Integrity test** — full checksum verification with a result
  dialog, not just a status-line whisper
- **Encrypted archives** — password prompt, remembered per archive
  so the user is asked once, never per action
- German and English interface through gettext; further languages
  drop in as additional po files

## Architecture

The backend layer (`src/backend/`) talks to the platform archive
tools — 7z and tar are legitimate system backends, the same way
a shell is. Everything was built against the *measured* behaviour
of those tools (the exact `-slt` listing grammar, the
backspace-driven progress stream), never against assumptions.
The UI layer (`src/ui/`) never blocks the main loop: workers
report through channels into a progress window that carries the
single cancel flag.

Key design decisions:

- **No FUSE, no mounts** — fulla is the classic archive window,
  deliberately complementary to Valkyrie's archive-as-folder model
- **Deferred navigation** — in-archive navigation never rebuilds
  the widget tree inside the triggering signal; the rebuild runs
  in a clean main-loop pass (this eliminated a whole class of
  freeze bugs, verified with gdb backtraces)
- **Selection feedback suppression** — the sidebar tree carries a
  suppress flag so rebuild artefacts are never mistaken for user
  navigation

## Building

```
cargo build --release
cargo test --release    # 11 tests
```

Runtime dependencies: `7z` (p7zip-full), `tar`, GTK 4.10+.

## License

GPL-3.0-or-later. Copyright (C) 2026 Jörg Schröder, LieraOS Project.
