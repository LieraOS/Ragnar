# TODO — ragnar-screenlock

## Open

- [ ] Drop the screenlock service from the daemon sources once
      `ragnar-core` builds without it (screenlock only stays
      compiled for `is_dimming` — goes away with the daemon split)
- [ ] `ScreenPowerSuspend/Resume`: keep an internal screen-off state
      if future services (OSD, notifications) need it
- [ ] `Dim`/`Undim` without a logind session: sysfs fallback
