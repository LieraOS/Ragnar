# ragnar-view — TODO

- **Drag-out: Dateien vom Desktop in Anwendungen ziehen (schwerwiegend).**
  Derzeit besitzen die Desktop-Symbole keine DragSource — ein Ziehen
  wird intern immer als Umpositionieren interpretiert, niemals als
  Daten-Drag. Folge: Drag & Drop vom Desktop in *irgendeine* App ist
  systemweit unmöglich (vermessen 2026-12-07, u. a. gegen ragnar-fulla).
  Erfordert die Umarchitektur der Icon-Interaktion: DragSource pro
  Symbol mit Datei-Content, Desktop selbst wird Drop-Ziel für das
  Umpositionieren, saubere Unterscheidung beider Gesten.
- Icon-Thumbnails für Bilder (thumbnails.rs-Pendant).
- Drag & Drop: Dateien aus anderen Apps auf den Desktop ziehen.
- Einstellungs-Schalter für Symbolanordnung in ragnar-settings.
- Papierkorb-Statusanzeige (voll/leer) über trash:/// Enumerator.
- Eigenschaften-Dialog für Icons.
- Übersetzungen des Settings-Panels „Desktop-Symbole" (ragnar-settings
  hat aktuell keinen Katalog).
- Vorlagen aus ~/Vorlagen für „Neues Dokument" (Cinnamon-Stil).
- Dateinamen-Effekte (src/fxlabel.rs, src/fxcfg.rs): weitere
  Modi denkbar (z. B. Regenbogen-Zyklus, Typewriter).
