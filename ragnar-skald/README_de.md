# LieraAudio - Audio-Kontrollanwendung

## Überblick
Eine native Wayland-Audio-Kontrollanwendung, geschrieben in Rust mit GTK4-Frontend und PipeWire-Backend.
Entworfen für die Integration mit einer eigenen Taskleiste — Rechtsklick auf das Lautsprechersymbol → Eigenschaften → öffnet diese Anwendung.

## Technologie-Stack
- **Sprache**: Rust
- **GUI-Framework**: GTK4
- **Display-Server**: Wayland (nativ)
- **Audio-System**: PipeWire (nativ)
- **Referenz**: Das Verzeichnis `eeffect/` enthält Easy-Effects-Quellcode, nur als Referenz (nicht Teil des finalen Builds)

## Phase 1: Ausgabegeräte-Kontrolle

### Ausgabegeräte-Einstellungen
- Auflistung aller verfügbaren Audio-Ausgabegeräte (Soundkarten, Headsets etc.)
- Geräte-Konfigurationsoptionen:
  - Stereo
  - Analog
  - Weitere Audioformate
- Balance-Einstellungen für Surround-Sound (5.1):
  - Vordere Lautsprecher
  - Hintere Lautsprecher
  - Subwoofer-Positionierung

### Lautstärkekontrolle
- Standardbereich: 0-100 %
- Boost-/Overdrive-Option:
  - Checkbox zur Aktivierung des Lautstärke-Boosts
  - Bei Aktivierung erweitert sich der Bereich auf 150 %
  - Muss ein echter Audio-Boost sein (keine Fake-UI)
  - Persistierte Benutzer-Präferenz (`audio_config.boost_enabled`): nur
    die Checkbox selbst ändert sie — niemals Lautstärke-Ereignisse oder
    Widget-Neuaufbauten — und die Scroll-Obergrenze der Taskleiste liest
    denselben Schlüssel

### Audio-Effekte (Ausgabe)
- **Reverb (Hall)**: 0 bis Stufe 10
- **Echo**: 0 bis Stufe 10
- **Bass/Equalizer**: Einstellbare Höhen und Tiefen
- **Clipping-Schutz**: ein Linked-Stereo-`fastLookaheadLimiter`
  (swh-plugins, −1 dBFS Deckel) ist immer die letzte Kettenstufe —
  EQ-/Echo-Anhebungen können an der Integer-Wandlung des Sink nicht
  mehr hart clippen. Wird sauber übersprungen, wenn swh-plugins nicht
  installiert ist.

## Phase 2: Eingabegeräte-Kontrolle

- Source-Aufzählung + Lautstärke/Stummschaltung (gleicher Codepfad wie Ausgabe)
- **Mikrofon-Effektkette** — virtuelle `Audio/Source`
  (`lieraaudio.mic.out`) wird zum Sitzungs-Standard-Eingang, sodass jede
  Anwendung das verarbeitete Signal aufnimmt:
  - Voice-Presets: Micky Maus (Pitch +7 st), Roboter (Ringmodulator),
    Frauenstimme (+6 st), Männerstimme (-5 st) — die Gender-Presets
    bekommen einen statischen Timbre-EQ (bq shelves) hinter dem Shifter,
    damit sie als andere Stimme klingen statt als Falsett; ein Live-
    „Tonhöhe"-Regler (-12..+12 st) stimmt den Shifter pro Stimme nach,
    solange ein Pitch-Preset aktiv ist
  - Rauschunterdrückung via rnnoise (`librnnoise_ladspa`, VAD-Schwelle) —
    fällt auf das `swh gate`-Noise-Gate zurück, wenn rnnoise fehlt
  - Leichtes Mikrofon-Echo (builtin `delay` + `mixer`, gedeckelter Wet-Gain)
  - **Terminaler Mono-Mixdown** — die Kette endet immer in einer
    Stereo→Mono-Stufe ((L+R)/2, builtin `mixer`), sodass `skald.mic.out`
    eine einkanalige Quelle ist: Sprache ist per Definition mono, und
    einseitige Kapseln (Mono-Mikro in einer Stereo-Buchse treibt nur
    einen Kanal) können Zuhörer nicht mehr als Ein-Ohr-Audio erreichen.
    Effektstufen sind stereo-interne Verkabelung; die Mono-Stufe besitzt
    das virtuelle Mikro in jeder Konfiguration, auch in der effektfreien
- **Live-Pegelmeter** — ein Capture-Stream meldet den Mikrofon-Peak ~20×/s,
  damit der Nutzer sieht, dass das Mikrofon tatsächlich lebt
- **„Anhören"-Vorschau** — `libpipewire-module-loopback` routet das
  verarbeitete Mikro auf die aktuelle Ausgabe (GUI-gebunden, stirbt mit dem Fenster)

## Persistenter Effekt-Daemon (`lieraaudio-fx`)

Filter-Chain-Module leben im PipeWire-Kontext des Prozesses, der sie
geladen hat — GUI-eigene Module würden mit dem Fenster sterben. Für
„aktiviert bleibt systemweit aktiviert, bis deaktiviert" besitzt ein
kleiner headless Daemon die Ketten:

- Wird von der GUI beim Aktivieren gestartet (Single-Instance über eine
  Unix-Socket-Sperre; idempotent, beliebig oft startbar)
- Beobachtet `settings.json` (mtime-Poll) und wendet jede Änderung
  idempotent an — Reglerbewegungen bauen nie Module neu
- Beendet sich selbst, sobald alle Ketten deaktiviert sind; ein
  XDG-Autostart-Eintrag stellt den konfigurierten Zustand nach dem Login wieder her
- Regleränderungen schreiben zusätzlich `params` direkt auf die
  (global sichtbaren) fx-Knoten — PipeWire akzeptiert Kontrollschreibzugriffe
  von jedem Client, Live-Updates funktionieren also ohne IPC-Protokoll

### Optionale LADSPA-Plugins (Voice-Presets / Noise-Gate / Limiter)

| Plugin | Paket | Verwendung |
|---|---|---|
| `librnnoise_ladspa.so` | gebaut aus werman/noise-suppression-for-voice | Rauschunterdrückung (bevorzugt) |
| `ladspa-rubberband.so` | `rubberband-ladspa` | Mickey/Frauen-/Männerstimmen-Pitchshift |
| `ringmod_1188.so` | `swh-plugins` | Roboterstimme |
| `gate_1410.so` | `swh-plugins` | Rauschreduktion (Fallback) |
| `pitch_scale_1193.so` | `swh-plugins` | Pitch-Fallback |
| `fast_lookahead_limiter_1913.so` | `swh-plugins` | Ausgabe-Clipping-Schutz |

Fehlende Plugins degradieren sauber: Die Stufe läuft als Passthrough
und die GUI markiert das Preset als nicht verfügbar (`(Plugin fehlt)`).

## Architektur-Hinweise
- Modulare Code-Struktur
- Alle Code-Kommentare auf Englisch
- Nutzerkommunikation auf Deutsch
- PipeWire-Integration für Audio-Kontrolle
- GTK4 für native Wayland-GUI

## Entwicklungsstand
- **Phase-1-Backend komplett**: echtes natives PipeWire-Backend
  (Registry-Aufzählung, Live-`Props`-Lautstärke/Stummschaltung, 150-%-Boost,
  Standard-Endpunkt-Umschaltung via `default`-Metadaten)
- GUI Ende-zu-Ende verdrahtet: Geräteliste, Regler, Stummschaltung, Boost — alles echt
- **Eingebaute Effekte live**: native `filter-chain`-Module —
  Bass-EQ (`bq_lowshelf`), Treble-EQ (`bq_highshelf`), Echo (`delay`),
  Reverb (`convolver` + synthetisierter IR), abgeschlossen von einem
  Stereo-Lookahead-Limiter bei −1 dBFS, damit Anhebungen die Ausgabe
  niemals clippen können. Kein EasyEffects für Alltagseffekte nötig;
  Live-Kontrolle via `SPA_PROP_params`.
- **Ketten-Lautstärke-Isolation**: jede Kettenstufen-Capture bekommt
  einen einzigartigen `media.name` — WirePlumber stellt Sink-Lautstärken
  per media.name wieder her, und ein geteilter Name ließ ein gespeichertes
  Profil die Endpunkt-Lautstärke des Nutzers auf jede interne Stufe
  verschmieren (Gain multiplizierte sich pro Stufe). Interne `.in`/`.out`-Knoten
  werden zusätzlich auf Unity gepinnt, und auseinandergelaufener
  `volume`/`channelVolumes`-Zustand wird bei Sichtung normalisiert.
- **Phase-2-Mikrofonkette live**: Denoise (rnnoise/gate) → Voice-Preset → Echo
  speist die virtuelle `lieraaudio.mic.out`-Quelle; Ende-zu-Ende verifiziert
  gegen ein echtes Mikrofon (Links + Default-Umlenkung + Teardown).
- **Effekte persistieren systemweit** via dem `lieraaudio-fx`-Daemon —
  unabhängig von der Lebensdauer des GUI-Fensters.
- `pw-cli`/Subprocess-Code vollständig entfernt; `tokio` entfernt
- Referenzmaterial verfügbar in den Verzeichnissen `eeffect/` und `pipewire/`

## Bauen & Ausführen
```bash
cargo build --release
./target/release/lieraaudio        # GUI
./target/release/lieraaudio-fx     # fx-Daemon (wird normalerweise von der GUI gestartet)
```

## Tests
```bash
cargo test        # Unit-Tests + Live-Daemon-Integrationstests
cargo clippy --all-targets
cargo fmt --check
```
Live-Tests werden automatisch übersprungen, wenn kein PipeWire-Daemon erreichbar ist.
