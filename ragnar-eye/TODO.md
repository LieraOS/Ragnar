# TODO — ragnar-eye

[Deutsche Version](TODO_de.md)

## Open

- Port the remaining exotic decoders: MSP, VICAR, VIFF,
  ILBM, MIFF, MNG, XWD, WBMP, PCX, SGI RGB, JP2/J2K
  (openjpeg). Re-add their extensions to
  `supported_extensions()` once a decoder actually works.
- Animated GIF/APNG: currently first frame only; add frame
  stepping.
- Decide the camera-RAW future: full raw development vs.
  honest "preview only" labelling (currently embedded thumbnails).
- Decide MTV: repair or drop (no reliable magic, 90s relic).
  untested.
- Scaled decoding for thumbnails (e.g. JPEG DCT scaling)
  instead of full-resolution decode plus downscale.
- Zoom-to-cursor anchoring — the wheel currently zooms around
  the centre.
- EXIF metadata in the properties dialog (camera, date
  taken).
- Single-instance behaviour: a second launch should hand the
  file to the running instance instead of opening a parallel
  process.
- Multi-page TIFF/DjVu navigation.
- Slideshow and image comparison views — decide whether they
  carry over.
- Package placement: decide whether ragnar-eye lands in the
  core image or as a recommended standalone package.
- Performance: scrolling/navigation stutters with certain formats
  (large decoded buffers) — profiling and optimization needed.
- Honest note: further defects are expected in day-to-day use that
  are not yet on the radar — fix them as they surface.
