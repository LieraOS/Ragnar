# ragnar-screenlock

Rust replacement for the screenlock part of the legacy `ragnar-daemon`.
Standalone session service owning `org.lieraos.ragnar.Screenlock` on
the session bus and handling idle orchestration.

## D-Bus methods (`/org/lieraos/ragnar/Screenlock`)

- `Lock()` — spawns the locker (`gtklock -d` with config/CSS lookup
  across `~/.config`, `/etc`, `/usr/share` under `ragnar-desktop/`;
  `swaylock` fallback using the `picture-uri` wallpaper)
- `Dim()` / `Undim()` — idle brightness via sysfs + logind
  `SetBrightness` (same as `ragnar-brightness-helper`)
- `ScreenPowerSuspend()` / `ScreenPowerResume()` — interface parity
  (wlopm powers the outputs)
- `OnBattery()` — AC/battery state via `/sys/class/power_supply`

## Idle orchestration

Builds the `swayidle` command line from the GSettings
(`org.gnome.desktop.session` `idle-delay`,
`org.gnome.desktop.screensaver` `lock-enabled`/`lock-delay`,
`org.gnome.settings-daemon.plugins.power` `idle-dim`/`idle-brightness`/
`sleep-inactive-*`, `org.gnome.desktop.lockdown` `disable-lock-screen`)
and respawns swayidle on every change.

**Locking semantics:** `lock-enabled` is the master switch for every
locking path — when off there is no idle lock and no lock-on-suspend
(the `before-sleep` hook is dropped too). Idle locking hangs on the
blank anchor: it fires `lock-delay` seconds after the screen powers
off, so with blanking disabled (`idle-delay` 0) there is no
automatic locking at all. No input combination can emit a
`timeout 0` to swayidle — the matrix is pinned by unit tests in
`src/idle.rs`.

## Live sessions: locking is dead by design

When the kernel command line carries the `boot=live` token (Debian
Live boots — never present on installed systems), the service changes
behaviour fundamentally:

- **swayidle is never started** — no idle lock, no screen blanking,
  no timed suspend. An installer session stays fully awake.
- **`Lock()` is a no-op** — manual locking (Super+L, the power-dialog
  tile) cannot fire either.

Reason: the live user is created without a password, so PAM can never
authenticate them at a lock screen. Any lock in a live session is not
an inconvenience but a permanent lockout mid-install. Installed
systems are completely unaffected — detection reads `/proc/cmdline`
once and matches the exact token, pinned by unit tests in
`src/live.rs`.

## Startup

Via XDG autostart (`org.lieraos.ragnar.Screenlock.desktop`). The
legacy daemon no longer registers the name as of `ragnar-core 1.0-22`,
so the handover is clean.

## Package

`packaging/build-deb.sh` → cargo-deb (also bundled in `ragnar-core`).
