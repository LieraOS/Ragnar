# TODO — ragnar-skald

## Offen

### Backend
- [ ] Geräteprofil-/Konfigurations-Umschaltung (EnumParams auf `Device`,
      z. B. Stereo-/Pro-Audio-Profile)
- [ ] Kanalweise Balance-Kontrolle für Surround (`channelVolumes`-Offsets)

### GUI
- [ ] Balance-UI für Mehrkanal-Endpunkte
- [ ] Mehrsprachige UI (de/en/es/fr) — die GUI-Texte sind weiterhin
      nur Deutsch

### Distribution / ISO
- [ ] Aufnahme in LieraOS LiveBuild `packages.chroot` (inkl. der
      Plugin-Abhängigkeiten `swh-plugins` und `rubberband-ladspa`)

## Notizen
- Erledigte Punkte werden zum Release-Zeitpunkt aus dieser Datei
  entfernt — die implementierten Features sind in README.md
  dokumentiert, die Release-Historie lebt im Git.
- Erweiterte Effekte bleiben bewusst optional → EasyEffects für
  LV2-Power-User.
- `eeffect/`- und `pipewire/`-Verzeichnisse sind nur Referenzmaterial.
- Alle Code-Kommentare auf Englisch; nutzerseitige Texte auf Deutsch.
- Die GUI vermeidet `gtk4::DropDown`/`gtk4::Switch` — sie laufen in
  manchen GTK-4.18-Builds im Layout auf Stack-Überlauf; stattdessen
  `ListBox`/`CheckButton`.
