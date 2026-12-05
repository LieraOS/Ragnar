# TODO — ragnar-wallpaper

## Offen

- [ ] background + crystal_dock_helper aus den Daemon-Sourcen
      entfernen, sobald `ragnar-core` ohne den Background-Service
      gebaut wird (mit der Daemon-Aufsplitterung)
- [ ] Unit-Test für die `picture-options` → swaybg-Mode-Tabelle
- [ ] Monitor-Refresh: swaybg neu spawnen, wenn sich die
      Output-Topologie ändert (Hotplug)

## Erledigt

- [x] Animiertes Hintergrundbild: Flag-Datei
      `wallpaper-animated` (`true`/`false`, überwacht per
      gio::FileMonitor) — `true` + Bildwahl spawnt einmalig
      `ragnar-livewall --image <Pfad>` für alle Monitore statt
      swaybg pro Output; Spawn-Fehler oder Flag `false` →
      normales swaybg-Set
- [x] 0.1.7: `livewall-effects.ini` wird nicht mehr beobachtet —
      seit ragnar-livewall 0.2.0 lädt es die Datei im Prozess
      heiß nach; der Respawn bei Änderung erzeugte nur noch einen
      Schwarzblitz (die frühere Respawn-Überwachung ist damit
      per Design überholt)
- [x] 0.1.8: Watchdog-Selbstdeadlock behoben — der Mutex-Guard in
      `if let Some(c) = LAST.lock().unwrap().clone()` lebt in
      Edition 2021 durch den ganzen if-let-Block, und apply()
      sperrt LAST beim Eintritt erneut: der allererste Watchdog-
      Respawn verkeilte die Hauptschleife des Daemons für immer
      in futex_do_wait. Außerdem: swaybg/livewall werden per
      absolutem Pfad gespawnt — eine veraltete Kopie in
      ~/.local/bin überlagerte sonst jeden paketierten Fix
