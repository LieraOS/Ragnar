# TODO — ragnar-screenlock

## Offen

- [ ] Screenlock-Dienst auch aus den Daemon-Sourcen entfernen, sobald
      `ragnar-core` ohne ihn gebaut wird (screenlock bleibt nur
      für `is_dimming` kompiliert — fällt mit der Daemon-Aufsplitterung)
- [ ] `ScreenPowerSuspend/Resume`: internen Screen-Off-State pflegen,
      falls künftige Dienste (OSD, Notifications) ihn brauchen
- [ ] `Dim`/`Undim` ohne logind-Session: sysfs-Fallback
