# ragnar-taskbar TODO

## Design-Regeln

- Kompositor-unabhängig: nur Standard-Wayland-Protokolle
  (layer-shell, ext-*, zwlr_foreign_toplevel) und eigene D-Bus-APIs —
  keine labwc-spezifischen Aufrufe
- Eine dokumentierte Ausnahme: `src/workspace/desktops.rs` schreibt
  labwcs rc.xml `<desktops number>`, weil ext-workspaces
  create_workspace von labwc nicht angeboten wird; ein künftiger
  Kompositor ersetzt nur diese Datei
- Applets sind in sich geschlossene Widgets, registriert in
  `src/applets/`; das Leisten-Layout ist eine geordnete Sequenz
  (Applets + Abstandshalter)
- Applet-Kontextmenüs bekommen nur dort einen „Einrichten …"-Eintrag,
  wo das Applet eigene Einstellungen hat (die Uhr hat sie);
  Über/entfernen wurden bewusst gestrichen — die Applet-Verwaltung
  lebt in den Leisten-Einstellungen
- Menüs verwenden NIEMALS GtkPopover auf Layer-Oberflächen — immer
  das Overlay-Surface-Prinzip in `src/menu.rs`
- `wayland-client` muss dlopen-gelinkt bleiben — ein harter Link
  zieht libwayland vor gtk4-layer-shell und bricht die
  Layer-Shell-Initialisierung
