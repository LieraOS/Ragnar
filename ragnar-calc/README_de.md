# ragnar-calc

Taschenrechner für den Ragnar-Desktop — Sitzungsbestandteil von
`ragnar-core`, in jeder vollständigen Installation enthalten.

*English version: [README.md](README.md)*

## Modi

Ein Eingabefeld, drei Modi über das Kopfleisten-Menü:

- **Standard**: Ziffern, `+ − × ÷`, Prozent, `±`, `x²`, `√`,
  `1/x`, Löschen/Rücktaste — plus die Speicherzeile
  `MC MR M+ M−`.
- **Erweitert** (wissenschaftlich): Klammern, `sin cos tan` +
  Umkehrfunktionen, `ln`, `log`, `eˣ`, `10ˣ`, `xʸ`, `mod`, `n!`,
  `|x|`, `π`, `e`, plus `DEG/RAD`-Umschalter.
- **Programmierer**: Hex-Ziffern `A–F`, bitweise
  `and or xor not`, Verschiebungen `shl shr << >>`, ein
  `HEX/DEZ/BIN`-Basiswähler und eine live Umrechnungszeile, die
  das Ergebnis in allen drei Basen zeigt. Zifferntasten, die die
  aktive Basis nicht darstellen kann, werden abgedunkelt.

## Verhalten — der Rechner-Vertrag

Alles in diesem Abschnitt ist durch die Testsuiten in `tests/`
abgesichert — der Parser-Vertrag plus ein End-to-End-Klicktest,
der die echten Tasten drückt. Ein Rückschritt lässt den Build
scheitern.

- **Immer korrekte Mathematik.** Operatorenrangfolge nach
  mathematischer Konvention: `-3^2` ist `-9`, Potenzen sind
  rechtsassoziativ (`2^3^2` = 512), `2^-3` funktioniert.
- **Prozent wie ein echter Taschenrechner**: `200+10%` = 220,
  `200−10%` = 180, `50%` allein = 0.5, `200*10%` = 20.
- **Nicht geschlossene Klammern werden vergeben** — `sin(30`
  wird einfach ausgewertet; niemand tippt die Schlussklammer
  nach einer Funktionstaste.
- **Nach `=`**: Eine Ziffer beginnt eine neue Rechnung, ein
  Operator rechnet auf dem Ergebnis weiter — getippt wie
  geklickt.
- **CE** löscht das letzte Token mit einem Tastendruck, **C**
  löscht alles; Escape löscht ebenfalls.
- Tasten bearbeiten den Eingabetext; `=` oder Enter wertet aus.
  Getippte Ausdrücke (`3*(4+sqrt(2))/7`) und Tasteneingabe sind
  gleichwertig.
- Komma- oder Punkt-Dezimalzahlen; Definitionsfehler erscheinen
  als „Fehler".

## Einheiten-Umrechnung

Einheiten rechnen direkt im Ausdruck um, in natürlicher
Schreibweise: `5cm in inch` → 1,97, `100c in f` → 212,
`1kg in lb` → 2,20, `2+3 cm in inch` rechnet erst, dann um.
Längen, Massen und Volumen nutzen exakte Faktoren, Temperaturen
rechnen affin. Unpassende Arten (`5cm in kg`) oder unbekannte
Einheiten melden ehrlich „Fehler" statt zu raten.

## Währungs-Umrechnung

Der Kopfleisten-Knopf `€/$` öffnet die Umrechnung: Betrag, zwei
Dropdowns (Von/Nach) mit den rund 30 Währungen der Europäischen
Zentralbank, und ein Ergebnis, das immer das Kursdatum zeigt.

- **Quelle**: offizielle EZB-Referenzkurse, einmal pro Arbeitstag
  publiziert — kostenlos, ohne Schlüssel, ohne Registrierung.
- **Einwilligung**: Die allererste Nutzung fragt ausdrücklich —
  „Immer erlauben" (gespeichert), „Nur diesmal" oder
  „Nicht erlauben". Vor dieser Entscheidung rührt nichts das
  Netz an.
- **Transparenz**: Das Kursdatum ist immer sichtbar; offline
  rechnen die zwischengespeicherten Kurse weiter und sind
  ehrlich als solche beschriftet. Keine Zahl ohne Herkunft.

## Speicher, Verlauf, Zwischenablage

- `M+`/`M−` werten die Eingabe zuerst aus — `5+3` M+ speichert 8.
- Der Verlauf (Kopfleiste `≡`) zeigt die letzten 50 Auswertungen
  als `Ausdruck = Ergebnis`; ein Klick übernimmt das Ergebnis.
- Der Verlauf übersteht Neustarts.
- Die Kopier-Taste (`⧉`) oder Strg+C legt die Anzeige in die
  Zwischenablage.

## Dateien

| Pfad | Inhalt |
| --- | --- |
| `~/.local/state/ragnar-calc/history` | gesicherter Verlauf |
| `~/.cache/ragnar-calc/ecb-rates` | zwischengespeicherte EZB-Kurse |
| `~/.config/ragnar-calc/currency-consent` | Netz-Einwilligung |

## Parser

Eigener Recursive-Descent-Parser (`src/parser/`): Bit-Ebenen
`or xor and shl shr` unterhalb der Arithmetik (C-Reihenfolge),
Bit-Operatoren nur für Ganzzahlen, `0x/0b/0o`-Literale in jedem
Modus, nackte Ziffernfolgen gelten im Programmierer-Modus in der
aktiven Basis.

GPL-3.0-or-later — Jörg Schröder / LieraOS Project
