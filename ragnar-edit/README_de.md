# Ragnar Edit

Nativer Wayland-Texteditor für den Ragnar-Desktop — der
Rust/GTK4-Nachfolger des Qt6-LieraEdit.

Copyright (C) 2026 Jörg Schröder — GPL-3.0-or-later.

## Funktionen

- Menüleiste (Datei / Bearbeiten / Ansicht / Einstellungen / Hilfe),
  Dokument-Tabs mit Änderungsmarkierung, Statuszeile (Zeile / Spalte)
- Syntax-Hervorhebung für C/C++, Python, JS/TS, JSON, XML, HTML,
  Bash, CMake, Dockerfile, YAML, CSS, Markdown, INI, Rust, PHP, SQL
- Eigenständiges Suchen (Strg+F) mit inkrementeller Suche beim
  Tippen, Schritten per Enter/Umschalt+Enter und Alle-Tabs-Option
- Suchen & Ersetzen (Strg+H) mit Groß-/Kleinschreibung, Ganzwort
  und Suche über alle Tabs; Alles-ersetzen respektiert die Optionen
  und zählt exakt, was es ersetzt
- Unicode-sichere Suche — korrekte Positionen bei Umlauten und
  Mehrbyte-Text
- Zeilennummern-Gutter, live umschaltbar in den Einstellungen
- Ehrliches Rückgängig: Löschketten werden zusammengefasst, das
  Sternchen verschwindet am Speicherstand
- Geänderte Dokumente tragen ein unübersehbares Sternchen im Tab-Titel
- Tabs mit Suchtreffern tragen eine Lupe während der Alle-Tabs-Suche
- Aktiver Tab ist akzentgetönt — auf einen Blick sichtbar, keine
  dünne Linie
- Öffnen oder Reinziehen von Dateien selektiert den neuen Tab;
  mehrere Dateien öffnen sich als mehrere Tabs ohne Wettlauf
- Sprachumschaltung wirkt sofort im laufenden Fenster — Menüs,
  Dialoge und Tab-Titel wechseln ohne Neustart
- Rückgängig/Wiederholen, Ausschneiden/Kopieren/Einfügen, Zoom,
  Drucken
- Progressives Laden großer Dateien: die erste Seite erscheint in
  Millisekunden, der Rest strömt mit ehrlicher Prozentanzeige nach —
  Speichern ist gesperrt, solange ein Dokument unvollständig ist
- Hintergrundladen großer Dateien in Stücken, Binärerkennung
- RTF → Klartext-Import, PDF-Textextraktion (nur lesend)
- Einstellungen: dunkles Thema, Schrift, Zeilenumbruch,
  Speicherintervall, Sprache
- Deutsche/englische Oberfläche über gettext

## Bauen

```bash
cargo build --release
```

Debian-Paket: bereitgestellt in `pkg/ragnar-edit` (`dpkg-deb --build`).
