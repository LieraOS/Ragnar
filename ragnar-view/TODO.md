# ragnar-view — TODO

- **Drag-out: dragging files from the desktop into applications
  (severe).** Desktop icons currently have no DragSource at all —
  every drag is interpreted internally as repositioning, never as a
  data drag. Consequence: drag and drop from the desktop into *any*
  application is impossible system-wide (measured 2026-12-07,
  verified against ragnar-fulla). Requires re-architecting the icon
  interaction layer: per-icon DragSource carrying file content, the
  desktop itself becomes the drop target for repositioning, clean
  discrimination between both gestures.
- Icon thumbnails for images.
- Drag & drop: drop files from other apps onto the desktop.
- Icon arrangement switch in ragnar-settings.
- Trash full/empty indicator via trash:/// enumerator.
- Properties dialog for icons.
- Translations for the settings "Desktop icons" section
  (ragnar-settings currently ships no catalog).
- ~/Templates support for "New Document" (Cinnamon-style).
- Filename effects (src/fxlabel.rs, src/fxcfg.rs): more modes
  possible (rainbow cycle, typewriter).
