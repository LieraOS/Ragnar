# TODO — ragnar-skald

## Open

### Backend
- [ ] Device profile/configuration switching (EnumParams on `Device`,
      e.g. Stereo/Pro-Audio profiles)
- [ ] Per-channel balance control for surround (`channelVolumes` offsets)

### GUI
- [ ] Balance UI for multi-channel endpoints
- [ ] Multilanguage UI (de/en/es/fr) — GUI strings are still German-only

### Distribution / ISO
- [ ] LieraOS LiveBuild `packages.chroot` inclusion (incl. the plugin
      dependencies `swh-plugins` and `rubberband-ladspa`)

## Notes
- Completed items are removed from this file at release time — the
  implemented features are documented in README.md, the release
  history lives in git.
- Advanced effects stay optional by design → EasyEffects for LV2 power
  users.
- `eeffect/` and `pipewire/` directories are reference material only.
- All code comments in English; user-facing text in German.
- GUI avoids `gtk4::DropDown`/`gtk4::Switch` — they stack-overflow in
  layout on some GTK 4.18 builds; `ListBox`/`CheckButton` used instead.
