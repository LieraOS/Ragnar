# TODO — ragnar-eye

[English version](TODO.md)

## Offen

- Verbleibende exotische Decoder portieren: MSP, VICAR,
  VIFF, ILBM, MIFF, MNG, XWD, WBMP, PCX, SGI RGB, JP2/J2K
  (openjpeg). Erst Extensions wieder in
  `supported_extensions()` aufnehmen, wenn ein Decoder läuft.
- Animierte GIF/APNG: aktuell nur erstes Frame; Frame-Stepping
  ergänzen.
- RAW-Zukunft entscheiden: echte RAW-Entwicklung oder ehrliche
  "nur Vorschau"-Kennzeichnung (derzeit eingebettete Thumbnails).
- MTV entscheiden: reparieren oder streichen (kein verlässliches
  Magic, Relikt aus den 90ern).
  Testdateien, diese Formate sind ungetestet.
- Skaliertes Dekodieren für Thumbnails (z. B. JPEG-DCT-
  Skalierung) statt Vollauflösung plus Verkleinerung.
- Zoom zum Mauszeiger — das Rad zoomt derzeit ums Zentrum.
- EXIF-Metadaten im Eigenschaften-Dialog (Kamera,
  Aufnahmedatum).
- Single-Instance-Verhalten: ein zweiter Start soll die Datei
  an die laufende Instanz reichen statt einen parallelen
  Prozess zu öffnen.
- Mehrseitige TIFF/DjVu-Navigation.
- Slideshow und Vergleichsansicht — entscheiden, ob sie
  übernommen werden.
- Paketplatzierung: entscheiden, ob ragnar-eye ins Core-Image
  oder als empfohlenes Standalone-Paket kommt.
- Geschwindigkeit: Scrollen/Navigation ruckelt bei bestimmten
  Formaten (große dekodierte Bilddaten) — Profiling und
  Optimierung nötig.
- Ehrlicher Hinweis: Weitere Fehler im Alltagseinsatz sind zu
  erwarten, die derzeit nicht auf dem Schirm sind — sie werden
  behoben, sobald sie auftauchen.
