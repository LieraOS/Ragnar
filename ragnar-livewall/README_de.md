# ragnar-livewall

Animiertes Hintergrundbild für den Ragnar-Desktop (Liera).

Ein kleiner `zwlr_layer_shell`-Client, der ein Hintergrundbild
auf die **Hintergrund-Ebene** des Compositors legt — denselben
Platz, den `swaybg` belegt — und langsame, prozedurale
Polarlicht-Schleier über den Himmelsbereich zeichnet. Da nur
Standard-Wayland-Protokolle benutzt werden, läuft es auf jedem
Layer-Shell-Compositor: heute labwc, später Odin.

## Funktionen

- Eine Hintergrund-Surface pro Monitor (Multi-Monitor-fähig)
- Prozedurale Aurora in einem OpenGL-Fragment-Shader gerendert
  (fbm-Rausch-Vorhänge mit wandernden Strahlen) in einer
  GtkGLArea — fällt auf das statische Bild zurück, falls GL
  scheitert. Adaptive Kadenz: 30 fps bei schnellen Effekten
  (Schnee, Regen, Glühwürmchen), 15 fps bei langsamen Szenen —
  beides günstig, weil der GL-Kompositing-Pfad erzwungen wird
  (`GSK_RENDERER=gl`: GTKs Vulkan-Pfad kostete gemessen ~11 ms
  pro Frame allein für die API-übergreifende Synchronisation;
  dieselbe Szene rendert ohne ihn in ~1 ms) und der Noise-Hash
  des Shaders reine ALU-Arbeit ist
- **Automatische Pause**: Sobald ein Fenster im Vollbild läuft
  (Spiele, Videos), friert die Animation auf null GPU-Kosten ein —
  erkannt über `zwlr_foreign_toplevel_v1` auf einer zweiten
  Wayland-Verbindung
- Hüttenlampen-Flackern auf dem Standard-Motiv: Fensterlicht
  schimmert, flackert gelegentlich oder geht kurz aus
- **Konfigurierbare Effekte** (Glow, Sterne, Nebel, Schnee, Regen,
  Glühwürmchen, Wolkenschatten) pro Hintergrundbild über
  `~/.config/ragnar-settings/livewall-effects.ini` — jeder ist ein
  schaltbarer Shader-Block; alle außer dem einzelnen Glow-Band
  akzeptieren bis zu vier Regionen.
  Regionen und Parameter sind Shader-Uniforms; der
  Effekt-Editor in ragnar-settings schreibt die Datei und seine
  GL-Vorschau rendert exakt das unter
  `/usr/share/ragnar-livewall/` installierte GLSL
- **Effekte live nachgeladen**: die Effekt-ini wird im laufenden
  Prozess binnen einer Sekunde neu gelesen — die Uniforms werden
  ohnehin pro Frame hochgeladen, neue Effekte blenden also ohne
  Neustart und ohne Schwarzblitz ein. Dieselbe Prüfung wertet um
  Mitternacht die Jahreszeit-Überlagerung neu aus: ein Festtags-
  Effekt erscheint und verschwindet von selbst
- Kein Tastaturfokus, kein Fensterrahmen — reines Hintergrundbild

## Benutzung

```sh
ragnar-livewall                # Standard-Hintergrundbild
ragnar-livewall --image P.png  # anderes Bild animieren
```

Aus dem Terminal starten; `Strg-C` beendet es. In einer
Ragnar-Sitzung spawnt der `ragnar-wallpaper`-Daemon es
automatisch (ein Prozess für alle Monitore), solange der Schalter
„Animiertes Hintergrundbild" in ragnar-settings an ist — die App
registriert keinen D-Bus-Namen (`ApplicationFlags::NON_UNIQUE`),
damit gespawnte Kinder nicht vorzeitig enden.

## Bauen

```sh
cargo build --release
```

Laufzeit-Abhängigkeiten: GTK 4.16+, ein Compositor mit
`zwlr_layer_shell_v1` (v4) und optional
`zwlr_foreign_toplevel_manager_v1` für die Auto-Pause.

## Geplant

- Pause bei Bildschirmsperre / Akkubetrieb
- Effekt-Konfiguration pro Hintergrundbild (Sidecar-Datei) +
  eigener Animations-Editor mit Live-Vorschau in ragnar-settings
- Live-Build-Integration nach Freigabe

## Lizenz

GPL-3.0-or-later. Copyright (C) Jörg Schröder.

## ### Manuelle Jahreszeiten-Steuerung: ragnar-season

`ragnar-season <fest>` pinnt die Jahreszeiten-Effektschicht für
Aufnahmen oder Vorführungen — live binnen einer Sekunde, ohne
Neustart, ohne Schwarzblitz:

```
ragnar-season jol           # Schnee über dem ganzen Bild
ragnar-season midsummer     # Glühwürmchen
ragnar-season winternights  # dichter Nebel
ragnar-season harvest       # Regen
ragnar-season ostara        # leichter Regen
ragnar-season freyfaxi      # warme Glühwürmchen
ragnar-season off           # Jahreszeiten-Schicht ganz unterdrücken
ragnar-season clear         # Kontrolle zurück an den Kalender
```

Das Werkzeug schreibt `[seasonal] override=<fest>` in die
`livewall-effects.ini`; der Kalender wird nur überlagert, nie
verändert. Der Jahreszeiten-Schalter in den Einstellungen bleibt
herrschend: bei `enabled=false` läuft nichts, gepinnt oder nicht.
