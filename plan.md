# agent-xlsx CLI plan

A small, agent-friendly CLI for reading and editing `.xlsx` files. Built on
[`umya-spreadsheet`](https://github.com/MathNya/umya-spreadsheet).

## Design principles

- **JSON in, JSON out.** Every read prints JSON; every write accepts JSON. No
  bespoke formats for agents to parse.
- **Uniform positional shape.** `agent-xlsx <verb> <file> [target] [payload]`
  for every subcommand. `file` is always positional #1.
- **Worksheet selection is one flag, everywhere.** `-w/--worksheet <NAME|INDEX>`
  on every subcommand that touches a sheet. Accepts a name or a 0-based index;
  if omitted, defaults to index `0`.
- **Writes are in-place.** No implicit backup. Optional `-o/--output <PATH>`
  writes to a different file instead of mutating in place. (We can add
  `--backup` later if needed.)
- **Stable exit codes.** `0` success, `2` usage error, `1` runtime (file not
  found, bad range, sheet missing, etc.). Errors print a one-line JSON
  `{"error": "..."}` to stderr so agents can parse them.
- **Ranges are Excel A1 notation.** `A1`, `A1:C10`, `B:B`, `3:3`. No mixed
  syntaxes.

## Global flags

| Flag | Meaning |
| --- | --- |
| `-w, --worksheet <NAME\|INDEX>` | Target worksheet (default: `0`). |
| `-o, --output <PATH>` | Write result to this path instead of editing in place. |
| `--pretty` | Pretty-print JSON output (default: compact). |

## Subcommands

### `create <file>`
Already implemented. Creates an empty workbook with a single default sheet.

Possible extension (not in v1): `--sheet-name <NAME>` to name the initial sheet.

### `list-sheets <file>`
Prints every sheet as JSON:

```json
[{"index": 0, "name": "Sheet1"}, {"index": 1, "name": "Data"}]
```

Backed by `Workbook::get_sheet_collection()` + `Worksheet::get_name()`.

### `read <file> <range>`
Read a cell or range; print JSON.

- Single cell (`A1`) → a single scalar (string / number / bool / null).
- 1D range (`A1:A5` or `A1:E1`) → flat JSON array.
- 2D range (`A1:C10`) → array of row arrays.
- Whole column / row (`B:B`, `3:3`) → auto-trimmed to the used range
  (`Worksheet::get_highest_column_and_row()`), then returned as above.

Flags:
- `-w/--worksheet` (standard).
- `--raw` — emit `{"value": ..., "type": "...", "formula": "..."}` per cell
  instead of a plain scalar, so agents can see types and formulas without a
  second round-trip. Uses `CellValue::get_data_type()` and `is_formula()`.

Type coercion for default (non-`--raw`) mode:
- `n` → JSON number
- `b` → JSON bool
- `s`/`str` → JSON string
- empty cell → JSON `null`

Backed by `Worksheet::get_cell()` / `get_cell_value_by_range()`.

### `edit <file> <range> <values>`
Positional-values form. `<values>` is a JSON literal (scalar | 1D array | 2D
array). Shape must match the range:

| Range kind | Allowed `values` shapes |
| --- | --- |
| Single cell `A1` | scalar |
| 1D row `A1:C1` | scalar (broadcast), or 1D array of length 3 |
| 1D col `A1:A3` | scalar (broadcast), or 1D array of length 3 |
| 2D `A1:C2` | scalar (broadcast), or 2D array `[[…],[…]]` matching dims |

Examples:
```
agent-xlsx edit foo.xlsx A1 42
agent-xlsx edit foo.xlsx A1:C1 '[1,2,3]'
agent-xlsx edit foo.xlsx A1:B2 '[[1,2],[3,4]]'
agent-xlsx edit foo.xlsx A1:Z100 0           # broadcast fill
```

Flags:
- `--formula` — treat string values starting with `=` as formulas
  (`Cell::set_formula`). On by default; `--no-formula` to disable.

Backed by `Worksheet::get_cell_mut(...).set_value(...)`.

### `insert <file> <json>`
Map form. `<json>` is an object mapping A1 addresses to values. No shape
validation beyond each key being a valid single-cell reference.

```
agent-xlsx insert foo.xlsx '{"A1": "Name", "B1": "Age", "A2": "Alice", "B2": 30}'
```

This is deliberately a parallel, non-overlapping style — for agents that prefer
to build up sparse edits as a dict. Under the hood, identical to repeated
single-cell `edit` calls.

### `style <file> <range> [style flags]`
Apply style to a cell or range. Scoped to a small v1 set — the things an agent
most often wants. Each flag is optional; only set attributes are changed.

Font flags (on `Style::get_font_mut()`):
- `--font <NAME>`
- `--font-size <F64>`
- `--bold` / `--no-bold`
- `--italic` / `--no-italic`
- `--underline` / `--no-underline`
- `--color <#RRGGBB>` — font color

Fill flags:
- `--bg <#RRGGBB>` — background color, via `Style::set_background_color_solid`.

Alignment:
- `--align <left|center|right>`
- `--valign <top|middle|bottom>`

Number format:
- `--number-format <FMT>` — Excel format string (e.g. `0.00`, `#,##0`, `yyyy-mm-dd`).

Applied via `Worksheet::set_style_by_range(range, &style)`.

Deferred for a later pass: borders, wrap text, merged cells, conditional
formatting, named styles.

### `resize-cols <file> <colrange> <width>`
Set column widths. `<colrange>` is `B`, `B:D`, or `*` for all used columns.
`<width>` is an `f64` in Excel column-width units.

```
agent-xlsx resize-cols foo.xlsx B:D 18.0
agent-xlsx resize-cols foo.xlsx A 40
```

Also: `--auto` to set auto-width (`Column::set_auto_width(true)`), in which case
`<width>` is omitted.

Backed by `Worksheet::get_column_dimension_mut(letter).set_width(w)`.

### `resize-rows <file> <rowrange> <height>`
Mirror of `resize-cols` for rows. `<rowrange>` is `3`, `3:10`, or `*`.
`<height>` is an `f64` in points.

Backed by `Worksheet::get_row_dimension_mut(&n).set_height(h)`.

## Shared internals

- **`open(path) -> Workbook`** wrapping `reader::xlsx::read`. A single helper
  so errors are formatted consistently.
- **`save(book, path, output: Option<Path>)`** — in-place or redirected.
- **`resolve_sheet(&mut book, sel: Option<&str>) -> &mut Worksheet`** — accepts
  name or index, returns the sheet or a structured error.
- **`parse_range(s) -> RangeSpec`** — normalizes `A1`, `A1:C10`, `B:B`, `3:3`
  into `{start: (col, row), end: (col, row), kind: Cell|Row1D|Col1D|Rect}`.
  One parser used by `read`, `edit`, and `style`.
- **`cellvalue_to_json(&CellValue) -> serde_json::Value`** and inverse.

New dependencies to add: `serde`, `serde_json`, `anyhow` (or `thiserror`).

## Error model

All errors go to stderr as one compact JSON line, e.g.:

```json
{"error": "sheet 'Datz' not found", "kind": "sheet_not_found"}
```

`kind` values: `io`, `parse_range`, `parse_json`, `sheet_not_found`,
`shape_mismatch`, `bad_address`, `xlsx`.

## What's out of scope for v1

- Adding/removing/renaming sheets (would need a `sheet add|rm|rename` group).
- Merge/unmerge cells.
- Borders, conditional formatting, data validation.
- Charts, images, comments.
- CSV import/export, password protection.
- Formula evaluation (umya stores formulas; it doesn't compute them).

Each is a clean follow-up command that fits the same `<verb> <file> …` shape.

## Rough command summary

```
agent-xlsx create       <file>
agent-xlsx list-sheets  <file>
agent-xlsx read         <file> <range>            [-w …] [--raw]
agent-xlsx edit         <file> <range> <values>   [-w …] [--no-formula]
agent-xlsx insert       <file> <json>             [-w …]
agent-xlsx style        <file> <range> [flags]    [-w …]
agent-xlsx resize-cols  <file> <colrange> <w>     [-w …] [--auto]
agent-xlsx resize-rows  <file> <rowrange> <h>     [-w …]
```
