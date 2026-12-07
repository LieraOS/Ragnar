# ragnar-fulla — TODO

## Ausstehende Funktionen

- **Drag-out**: Einträge aus dem Archiv in andere Anwendungen ziehen —
  braucht ehrliche Entpack-Zwischenlagerung (erst in den Sitzungs-
  Zwischenspeicher entpacken, dann die Dateien als Drag-Inhalt anbieten)
- **Werkzeugleisten-Ergonomie** — das Design der Knopfreihe wird vom
  Benutzer noch festgelegt (Icon-Größe/-Stil, Kopfleiste vs. eigene
  Werkzeugleiste)
- Mehrteilige (gesplittete) Archive erstellen und zusammenführen
- SFX-Archive erstellen — Kandidat, noch nicht entschieden
- Paketierung als .deb (cargo-deb-Metadaten liegen bereits vor)

## Integration (der große verbleibende Brocken)

- **Valkyrie-Einstellungssektion „Archive"**: der Benutzer wählt, wie
  Archive geöffnet werden — als Ordner in Valkyrie (Archiv-als-Ordner)
  oder in fullas Archivfenster
- **MIME-Umstellung**: die Archiv-MIME-Zuordnungen von file-roller
  auf fulla umziehen
- **file-roller-Abhängigkeit entfernen** aus dem Valkyrie-Paket,
  sobald fulla installiert und zugeordnet ist

## Bekannte Lücken

- ERLEDIGT (zip/7z): bearbeitete Mitglieder werden nach einer Schreibpause automatisch zurückgeschrieben. Offen: die tar-Familie meldet ehrlich die Nicht-Aktualisierbarkeit — Neuschreiben des gesamten Stroms bleibt Kandidat

- Der Entpack-Fortschritt der tar-Familie ist stufenlos (tar meldet keine Prozente; der Balken vollendet sich am Ende) und Regel-Erinnerungen

- fulla-Dateien bleiben innerhalb der 400±10-Zeilen-Projektregel
- Der Desktop-Drag-out gehört zu ragnar-view (siehe dessen TODO) —
  fulla empfängt nur; der Desktop kann derzeit nicht senden
