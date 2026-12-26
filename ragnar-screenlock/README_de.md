# ragnar-screenlock

Rust-Ersatz für den Screenlock-Teil des legacy `ragnar-daemon`.
Eigenständiger Session-Dienst, der `org.lieraos.ragnar.Screenlock`
auf dem Session-Bus besitzt und die Idle-Orchestrierung übernimmt.

## D-Bus-Methoden (`/org/lieraos/ragnar/Screenlock`)

- `Lock()` — startet den Locker (`gtklock -d` mit Config/CSS-Auflösung
  über `~/.config`, `/etc`, `/usr/share` in `ragnar-desktop/`; Fallback
  `swaylock` mit Wallpaper aus `picture-uri`)
- `Dim()` / `Undim()` — Idle-Helligkeit über sysfs + logind
  `SetBrightness` (wie `ragnar-brightness-helper`)
- `ScreenPowerSuspend()` / `ScreenPowerResume()` — Schnittstellen-
  Parität (wlopm schaltet die Ausgänge)
- `OnBattery()` — AC/Akku-Zustand via `/sys/class/power_supply`

## Idle-Orchestrierung

Baut die `swayidle`-Kommandozeile aus den GSettings
(`org.gnome.desktop.session` `idle-delay`,
`org.gnome.desktop.screensaver` `lock-enabled`/`lock-delay`,
`org.gnome.settings-daemon.plugins.power` `idle-dim`/`idle-brightness`/
`sleep-inactive-*`, `org.gnome.desktop.lockdown` `disable-lock-screen`)
und respawnt swayidle bei jeder Änderung.

**Sperr-Semantik:** `lock-enabled` ist der Hauptschalter für jeden
Sperrpfad — bei ausgeschaltetem Schalter gibt es weder eine
Idle-Sperre noch eine Sperre bei Bereitschaft (der `before-sleep`-Hook
entfällt ebenfalls). Die Idle-Sperre hängt am Blank-Anker: Sie feuert
`lock-delay` Sekunden nach dem Ausschalten des Bildschirms — bei
ausgeschaltetem Blanken (`idle-delay` 0) gibt es folglich keine
automatische Sperre. Keine Eingabekombination kann ein `timeout 0`
an swayidle abgeben — die Matrix ist durch Unit-Tests in `src/idle.rs`
abgesichert.

## Live-Sessions: Sperren ist per Design tot

Trägt die Kernel-Kommandozeile das Token `boot=live` (Debian-Live-
Boots — auf installierten Systemen niemals vorhanden), ändert der
Dienst sein Verhalten grundlegend:

- **swayidle wird nie gestartet** — keine Idle-Sperre, kein
  Bildschirm-Blanken, kein zeitgesteuertes Suspend. Eine
  Installer-Session bleibt vollständig wach.
- **`Lock()` ist eine No-Op** — auch manuelles Sperren (Super+L, die
  Kachel im Power-Dialog) kann nicht auslösen.

Grund: Der Live-Benutzer wird ohne Passwort angelegt, PAM kann ihn an
einem Sperrbildschirm also niemals authentifizieren. Jede Sperre in
einer Live-Session ist keine Unannehmlichkeit, sondern ein permanenter
Aussperr-Zustand mitten in der Installation. Installierte Systeme
bleiben vollständig unberührt — die Erkennung liest `/proc/cmdline`
einmalig und matcht das exakte Token, abgesichert durch Unit-Tests in
`src/live.rs`.

## Start

Per XDG-Autostart (`org.lieraos.ragnar.Screenlock.desktop`). Der
legacy Daemon registriert den Namen ab `ragnar-core 1.0-22` nicht
mehr, sodass der Wechsel sauber ist.

## Paket

`packaging/build-deb.sh` → cargo-deb (zusätzlich gebündelt in
`ragnar-core`).
