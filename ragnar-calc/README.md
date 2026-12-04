# ragnar-calc

Calculator for the Ragnar desktop — session component shipped in
`ragnar-core`, so a complete installation always includes it.

*Deutsche Version: [README_de.md](README_de.md)*

## Modes

One expression entry, three modes from the header dropdown:

- **Standard**: digits, `+ − × ÷`, percent, `±`, `x²`, `√`, `1/x`,
  clear/backspace — plus the memory row `MC MR M+ M−`.
- **Erweitert** (scientific): parentheses, `sin cos tan` +
  inverses, `ln`, `log`, `eˣ`, `10ˣ`, `xʸ`, `mod`, `n!`, `|x|`,
  `π`, `e`, plus a `DEG/RAD` unit switch.
- **Programmierer** (programmer): hex digits `A–F`, bitwise
  `and or xor not`, shifts `shl shr << >>`, a `HEX/DEC/BIN` base
  switch and a live conversion row showing the result in all
  three bases at once. Digit buttons the active base cannot
  represent are dimmed.

## Behaviour — the calculator contract

Everything in this section is pinned by the test suites in
`tests/` — the parser contract plus an end-to-end keypad test
that clicks the real buttons. A regression fails the build.

- **Correct maths, always.** Operator precedence follows the
  mathematical convention: `-3^2` is `-9`, powers are
  right-associative (`2^3^2` = 512), `2^-3` works.
- **Percent like a real calculator**: `200+10%` = 220,
  `200−10%` = 180, `50%` alone = 0.5, `200*10%` = 20.
- **Unclosed parentheses are forgiven** — `sin(30` just
  evaluates; nobody types the closing paren after a function key.
- **After `=`**: a digit starts a new calculation, an operator
  continues on the result — typed or clicked alike.
- **CE** erases the trailing token in one press, **C** clears
  everything; Escape clears too.
- Buttons edit the entry text; `=` or Enter evaluates. Typed
  expressions (`3*(4+sqrt(2))/7`) and button input are equivalent.
- Comma or dot decimals; domain errors show as "Fehler".

## Unit conversion

Units convert right inside the expression, in natural writing:
`5cm in inch` → 1.97, `100c in f` → 212, `1kg in lb` → 2.20,
`2+3 cm in inch` evaluates first, then converts. Lengths, masses
and volumes use exact factors; temperatures convert affinely.
Mismatched kinds (`5cm in kg`) or unknown units honestly error
instead of guessing.

## Currency conversion

The header button `€/$` opens the converter: amount, two
dropdowns (from/to) covering the ~30 currencies of the European
Central Bank, and a result that always shows the rate date.

- **Source**: official ECB reference rates, published once per
  working day — free of charge, no key, no registration.
- **Consent**: the first use ever asks explicitly — "always
  allow" (persisted), "this time only", or "don't allow".
  Nothing touches the network before that decision.
- **Transparency**: the rate date is always visible; offline the
  cached rates keep working and are honestly labelled as cached.
  No number without its origin.

## Memory, history, clipboard

- `M+`/`M−` evaluate the entry first, so `5+3` M+ stores 8.
- The history popover (header `≡`) lists the last 50 evaluations
  as `expression = result`; clicking a row reuses the result.
- History survives restarts.
- The copy button (`⧉`) or Ctrl+C puts the display into the
  clipboard.

## Files

| Path | Content |
| --- | --- |
| `~/.local/state/ragnar-calc/history` | persisted history |
| `~/.cache/ragnar-calc/ecb-rates` | cached ECB rates |
| `~/.config/ragnar-calc/currency-consent` | network consent decision |

## Parser

Own recursive-descent parser (`src/parser/`): bitwise levels
`or xor and shl shr` below arithmetic (C ordering), integer-only
bitwise semantics, `0x/0b/0o` literals in any mode, bare tokens
read in the active base in programmer mode.

GPL-3.0-or-later — Jörg Schröder / LieraOS Project
