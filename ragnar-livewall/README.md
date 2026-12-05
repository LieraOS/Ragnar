# ragnar-livewall

Animated live wallpaper for the Ragnar desktop (Liera).

A small `zwlr_layer_shell` client that puts a wallpaper picture on
the compositor's **background layer** — the same slot `swaybg`
occupies — and draws slow procedural aurora veils across the sky
region. Because it uses only standard Wayland protocols it runs on
any layer-shell compositor: labwc today, Odin later.

## Features

- One background surface per monitor (multi-monitor aware)
- Procedural aurora rendered in an OpenGL fragment shader
  (fbm-noise curtains with drifting ray striations) on a
  GtkGLArea — falls back to the static picture if GL init
  fails. Adaptive cadence: 30 fps while fast effects (snow,
  rain, fireflies) run, 15 fps for slow scenes — both cheap,
  because the GL compositing path is forced (`GSK_RENDERER=gl`:
  GTK's Vulkan path cost ~11 ms/frame in cross-API sync alone,
  measured; the whole scene renders in ~1 ms without it) and
  the shader's noise hash is pure ALU
- **Automatic pause**: when any toplevel window goes fullscreen
  (games, video) the animation freezes to zero GPU cost, detected
  via `zwlr_foreign_toplevel_v1` on a second Wayland connection
- Cabin lamp flicker on the stock artwork: lit windows
  shimmer, occasionally burst-flicker or briefly go out
- **Configurable effects** (glow, stars, mist, snow, rain,
  fireflies, cloud shadows) per wallpaper via
  `~/.config/ragnar-settings/livewall-effects.ini` — each is a
  toggleable shader block; all but the single-band glow accept up
  to four regions. Regions and parameters are shader uniforms; the
  effects editor in
  ragnar-settings writes the file and its GL preview runs the
  very GLSL installed under `/usr/share/ragnar-livewall/`
- **Hot effect reload**: the effects ini is re-read in-process
  within a second of any change — uniforms upload per frame
  anyway, so new effects fade in with no respawn and no black
  flash. The same check re-evaluates the seasonal overlay at
  midnight: a festival effect appears and vanishes by itself
- No keyboard focus, no window frame — pure wallpaper

## Usage

```sh
ragnar-livewall                # stock wallpaper
ragnar-livewall --image P.png  # animate a different picture
```

Run it from a terminal; `Ctrl-C` stops it. On a Ragnar session the
`ragnar-wallpaper` daemon spawns it automatically (one process for
all monitors) while the *Animated wallpaper* switch in
ragnar-settings is on — the app registers no D-Bus name
(`ApplicationFlags::NON_UNIQUE`) so spawned children never exit
early.

## Building

```sh
cargo build --release
```

Runtime dependencies: GTK 4.16+, a compositor with
`zwlr_layer_shell_v1` (v4) and optionally
`zwlr_foreign_toplevel_manager_v1` for the auto-pause.

## Planned

- Pause on lock screen / battery
- Per-wallpaper effect sidecar config + custom animation editor
  with live preview in ragnar-settings
- Live-build integration once approved

## License

GPL-3.0-or-later. Copyright (C) Jörg Schröder.

## ### Manual seasonal control: ragnar-season

`ragnar-season <event>` pins the seasonal effect layer for recordings
or demos — live within a second, no restart, no black flash:

```
ragnar-season jol           # snow over the whole image
ragnar-season midsummer     # fireflies
ragnar-season winternights  # dense mist
ragnar-season harvest       # rain
ragnar-season ostara        # light rain
ragnar-season freyfaxi      # warm fireflies
ragnar-season off           # suppress the seasonal layer entirely
ragnar-season clear         # hand control back to the calendar
```

The tool writes `[seasonal] override=<event>` into
`livewall-effects.ini`; the calendar is only overridden, never edited.
The settings panel's seasonal switch stays authoritative: with
`enabled=false` no seasonal effect runs, pinned or not.
