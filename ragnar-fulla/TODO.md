# ragnar-fulla — TODO

## Pending features

- **Drag-out**: drag entries out of the archive into other
  applications — needs honest extraction staging (extract to a
  session cache first, then offer the staged files as drag content)
- **Toolbar ergonomics** — button row design is under review by
  the user (icon size/style, header bar vs. dedicated toolbar)
- Multi-volume (split) archive creation and joining
- SFX archive creation — candidate, not yet decided
- Package as .deb (cargo-deb metadata is already in place)

## Integration (the big remaining chunk)

- **Valkyrie settings section "Archive"**: let the user choose how
  archives open — as folder inside Valkyrie (archive-as-folder)
  or in fulla's archive window
- **MIME migration**: move archive MIME associations away from
  file-roller to fulla
- **Remove the file-roller dependency** from the Valkyrie package
  once fulla is installed and associated

## Known gaps

- DONE (zip/7z): edited members are written back automatically after a quiet moment. Remaining: tar family reports honestly that the format cannot be updated — full-stream rewrite stays a candidate

- Extraction progress for the tar family is step-less (tar emits no percentages; the bar completes at the end) and rules reminders

- desktop.rs-sized files in other components aside: fulla files
  stay within the 400±10 line project rule
- Desktop drag-out belongs to ragnar-view (see its TODO) — fulla
  only receives; the desktop currently cannot send
