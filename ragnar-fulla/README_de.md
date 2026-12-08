# ragnar-fulla — FULLA

FULLA ist die Archivverwaltung des Ragnar-Desktops. Sie erstellt,
durchsucht, prüft und entpackt Archive: zip, 7z, die tar-Familie —
und alles, was 7-Zip lesen kann (rar, iso, cab und die lange Liste
rein lesbarer Formate). Sie ist eine eigenständige Komponente:
Es wird keine fremde Archiv-Oberfläche installiert oder benötigt.

## Funktionen

- **Durchsehen ohne Entpacken** — Archive öffnen sich wie Dokumente:
  Ordnerbaum-Seitenleiste, Spaltenansicht (Name, Größe, Gepackt,
  Geändert), implizite zip-Verzeichnisse werden aus den Pfaden
  synthetisiert
- **Öffnen mit der Systemanwendung** — ein Doppelklick lagert den
  Eintrag in einen Sitzungs-Zwischenspeicher aus und übergibt ihn an
  die Standardanwendung des Desktops; der Speicher wird beim
  Schließen des Fensters entsorgt
- **Entpacken** — ganzes Archiv oder ausgewählte Einträge,
  Zielwahl, Konfliktbehandlung (überschreiben / überspringen /
  beide behalten), Fortschrittsfenster mit funktionierendem Abbruch
- **Erstellen** — zip, 7z, tar.gz, tar.xz; Kompressionsstufe;
  AES-Verschlüsselung, einschließlich Dateinamen-Verschlüsselung
  bei 7z (fähigkeitsehrlich: Bedienelemente deaktivieren sich für
  Formate, die nicht können, was sie versprechen würden)
- **Archive verändern** — Dateien hinzufügen (Auswahl oder Drag &
  Drop aufs Fenster), Einträge löschen — nach jeder Änderung wird
  die Archivwahrheit neu gelesen statt Annahmen zu vertrauen;
  Dateien aufs leere Fenster gezogen öffnen stattdessen den
  Erstellungsdialog mit eben diesen — der Archivname wird aus der
  ersten Datei vorgeschlagen
- **Integritätsprüfung** — vollständige Prüfsummen-Verifikation mit
  Ergebnisdialog, nicht nur Statuszeilen-Geflüster
- **Verschlüsselte Archive** — Passwortabfrage, pro Archiv gemerkt:
  einmal gefragt, nie pro Aktion
- Deutsche und englische Oberfläche über gettext; weitere Sprachen
  ergänzen sich als zusätzliche po-Dateien

## Architektur

Die Backend-Schicht (`src/backend/`) spricht mit den Archiv-Werkzeugen
der Plattform — 7z und tar sind legitime System-Backends, so wie eine
Shell es ist. Alles wurde gegen das *vermessene* Verhalten dieser
Werkzeuge gebaut (die exakte `-slt`-Listengrammatik, der
rückschrittgesteuerte Fortschrittsstrom), niemals gegen Annahmen.
Die UI-Schicht (`src/ui/`) blockiert den Hauptloop niemals: Worker
berichten über Kanäle in ein Fortschrittsfenster, das die einzige
Abbruch-Flagge trägt.

Zentrale Entwurfsentscheidungen:

- **Kein FUSE, keine Mounts** — fulla ist das klassische Archivfenster,
  bewusst ergänzend zu Valkyries Archiv-als-Ordner-Modell
- **Verzögerte Navigation** — die Navigation im Archiv baut den
  Widget-Baum niemals innerhalb des auslösenden Signals um; der Umbau
  läuft in einem sauberen Hauptloop-Durchlauf (das beseitigte eine
  ganze Klasse von Einfrierfehlern, verifiziert mit gdb-Backtraces)
- **Unterdrückung der Selektionsrückkopplung** — der Seitenleisten-Baum
  trägt eine Sperrflagge, damit Neuaufbau-Artefakte niemals für
  Benutzernavigation gehalten werden

## Bauen

```
cargo build --release
cargo test --release    # 11 Tests
```

Laufzeit-Abhängigkeiten: `7z` (p7zip-full), `tar`, GTK 4.10+.

## Lizenz

GPL-3.0-or-later. Copyright (C) 2026 Jörg Schröder, LieraOS Project.
