# Ragnar Edit

Native Wayland text editor for the Ragnar desktop — the Rust/GTK4
successor to the Qt6 LieraEdit.

Copyright (C) 2026 Jörg Schröder — GPL-3.0-or-later.

## Features

- Menu bar (File / Edit / View / Settings / Help), document tabs
  with dirty indicators, status bar (Line / Column)
- Syntax highlighting for C/C++, Python, JS/TS, JSON, XML, HTML,
  Bash, CMake, Dockerfile, YAML, CSS, Markdown, INI, Rust, PHP, SQL
- Standalone Find (Ctrl+F) with incremental search-as-you-type, stepping
  via Enter/Shift-Enter and an all-tabs option
- Find & Replace (Ctrl+H) with match-case, whole-word and search across all tabs;
  replace-all honours the options and counts exactly what it replaces
- Unicode-safe search — correct positions for umlauts and multibyte text
- Line-number gutter with live toggle in the settings
- Honest undo: deletion chains coalesce, the dirty star clears at the savepoint
- Dirty documents carry an unmistakable star in the tab title
- Tabs holding search matches carry a magnifier during all-tabs search
- Active tab is accent-tinted — visible at a glance, not a thin line
- Opening or dropping files selects the new tab; several files open
  as several tabs without racing
- Language switching applies instantly in the running window —
  menus, dialogs and tab titles retranslate without a restart
- Undo/redo, cut/copy/paste, zoom, printing
- Progressive streaming load for huge files: the first page shows
  in milliseconds, the rest flows in with an honest percentage —
  saving is locked while a document is incomplete
- Chunked background file loading, binary detection
- RTF → plain-text import, PDF read-only text extraction
- Settings: dark theme, font, word wrap, auto-save interval, language
- English/German UI via gettext

## Build

```bash
cargo build --release
```

Debian package: staged in `pkg/ragnar-edit` (`dpkg-deb --build`).
