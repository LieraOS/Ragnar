# TODO — ragnar-wallpaper

## Open

- [ ] Remove background + crystal_dock_helper from the daemon
      sources once `ragnar-core` builds without the background
      service (with the daemon split)
- [ ] Unit test for the `picture-options` → swaybg mode table
- [ ] Monitor refresh: respawn swaybg on output topology changes
      (hotplug)

## Done

- [x] Animated wallpaper: `wallpaper-animated` flag file
      (`true`/`false`, monitored via gio::FileMonitor) — `true` +
      image choice spawns one `ragnar-livewall --image <path>`
      process covering all monitors instead of per-output swaybg;
      spawn failure or flag `false` → normal swaybg set
- [x] 0.1.7: stopped watching `livewall-effects.ini` — since
      ragnar-livewall 0.2.0 hot-reloads it in-process, the respawn
      on edit only caused a black flash (the earlier respawn watch
      is obsolete by design)
- [x] 0.1.8: fixed the watchdog self-deadlock — the mutex guard in
      `if let Some(c) = LAST.lock().unwrap().clone()` lives through
      the whole if-let body in edition 2021, and apply() re-locks
      LAST on entry: the very first watchdog respawn wedged the
      daemon's main loop in futex_do_wait forever. Also: spawn
      swaybg/livewall by absolute path — a stale copy in
      ~/.local/bin used to shadow every packaged fix
