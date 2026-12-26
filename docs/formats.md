# Small formats: hex, txt2, SLK, .wts, markup

The hex editor, article markup, tables, string tables and what the game reads
in its texts. Code is named in each section; the server's in `server/src/`.

## Hex editor

Any file opens in it (`wc3.hex`, Open in Hex Editor; `extension/hex.js`):
offsets, hex, text, only the rows in view drawn (a big file scrolls as a
small one). A byte picked by click or arrows (Tab: hex or text), typed over, an
undo each, saved as the file (nameless `_unknown` files read-only). Shift +
click/arrows/Home/End or a drag selects; Cmd+A, Escape, Cmd+C (hex, or text
from the text pane). The side table: selection size and every number it fits
(int8 … float64, LE and BE) and as text (one byte: 8 from it). Go to (`0x1F` or
`31`); Save As… copies any file, one in a map too.

**A file its editor can't read opens here instead,** the error over it,
the bytes read before the stop in another colour, the byte stopped at
picked. The server says it in its error (`(at byte 0x16C)`:
`parser_rs::bin::BinError`; a model's text writer `mdx_rs::mdl::stops_at`).

## txt2

XGM's article markup (`.txt2`), highlighted by the server with
[txt2-rs](../../txt2-rs/README.md); unclosed blocks (`((cut`/`((кат` without
`))`, `>>` without `<<`) are errors; every Russian keyword has an English
twin (`((code`, `((layout` …). **Open Preview to the Side** (title button,
`Cmd+K V`; `Cmd+Shift+V` in place): the page as the site shows it, live,
scroll synced both ways, a double click goes to the line, links open in
the browser.

## SLK tables

A `.slk` opens as a table to edit; **Open as Text** / **Open as Table**
switch (title bar, Reopen Editor With, Explorer). The text is highlighted
and checked by [slk-rs](../../slk-rs/README.md) (records, values, formulas,
comments; parse errors and lint as typed).

- **The table is the same document:** the server reads the sheet from the
  text and turns a written cell into the fewest text edits (`sheet.rs`,
  `slk_rs::set_cell`): the cell's `K` changes, a new cell a record in
  reading order, a cleared one loses its record, neighbours keep their
  place (`X`, `Y` carry over). Input becomes a number, `TRUE`/`FALSE`, an
  error (`#VALUE!`) or text; a text cell stays text; `"quoted"` is text.
- **Drawn on a canvas, only what's in view** (`webview/slk.js`).
- Column letters, row 1 (**Row 1 as header**), row numbers and column A
  (**Freeze column A**) stay in view; **Find rows** keeps matching rows;
  arrows, Page Up/Down, Home/End (Ctrl/Cmd: edges); Enter, F2, double
  click or typing edits, Enter/Tab write and move, Escape cancels, Delete
  clears; copy/paste a cell or a tab-separated block; numbers right,
  booleans and errors coloured, formulas italic, comments marked; hover
  shows a cell's text, formula, comment.

## String tables

`.wts` ([wts-rs](../../wts-rs/README.md)): `STRING` headers, WE's comments,
text and colour codes (`|cffff0000`, `|r`, `|n`) highlighted; parse errors
and `duplicate-string`. **Hover on `TRIGSTR_<n>`** in any file shows its
text (colours, line breaks, WE's comments on what uses it) from the
`war3map.wts` next to the file (same folder or same map), an open one as
edited (`trigstr.rs`). Files are read without their BOM (WE writes one),
so positions agree.

## Text markup

What the game reads in a text it shows, in BNI values (`war3mapSkin.txt`,
`war3mapMisc.txt`, the game's tables …) and JASS strings
(`parser_rs::markup`):

- `|cAARRGGBB` (`|C` too): highlighted as a keyword, with the color
  picker; a color picked is written back as it was written (`|C`,
  capitals). `|r`, `|n`: keywords.
- `%d`, `%s` (`%` and a letter): what a format fills in, as `~Name` in
  `TriggerStrings.txt` (parameters).
- Links (`http://…`, up to a space, a quote or `|`): open on a click
  (the server's `PathLinks`, container `url`); their `//` is no
  `comment-in-value`.
- `TRIGSTR_<n>` (not inside a word): a macro, string `n` of the map's
  `war3map.wts`; its hover shows the text (the table beside the file,
  else the project's: the last root with one, so a root's
  `scripts\war3map.j` reads the root's).

