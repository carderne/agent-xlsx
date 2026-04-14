# agent-xlsx skill

A small CLI for reading and editing `.xlsx` files. Every read prints JSON; every write accepts JSON. Worksheets are selected with `-w/--worksheet` (name or 0-based index; defaults to the first sheet).

The `agent-xlsx` binary is already installed on PATH.

## Commands

```
agent-xlsx create       <file>
agent-xlsx list-sheets  <file>
agent-xlsx read         <file> <range>            [-w …] [--raw] [--pretty]
agent-xlsx edit         <file> <range> <values>   [-w …] [-o OUT] [--no-formula]
agent-xlsx insert       <file> <json>             [-w …] [-o OUT] [--no-formula]
agent-xlsx style        <file> <range> [flags]    [-w …] [-o OUT]
agent-xlsx resize-cols  <file> <colrange> <w>     [-w …] [-o OUT] [--auto]
agent-xlsx resize-rows  <file> <rowrange> <h>     [-w …] [-o OUT]
```

## Ranges (A1 notation)

`A1` cell · `A1:C10` rect · `B:B` whole col · `3:3` whole row · `B:D` col range · `3:10` row range.

## Reading

`read` prints JSON. Shape follows range: cell→scalar, 1D→array, 2D→array of arrays. Empty→`null`. Formula with no cached value returns the formula string. `--raw` returns `{"value","type","formula"?}` per cell.

For bulk data, redirect to a file (`agent-xlsx read book.xlsx A:Z > dump.json`) and process with `jq`/grep instead of loading the whole payload into your context.

## Writing

**`edit <range> <values>`** positional, values match range dims:
```
agent-xlsx edit book.xlsx A1 42
agent-xlsx edit book.xlsx A1:C1 '[1,2,3]'
agent-xlsx edit book.xlsx A1:B2 '[[1,2],[3,4]]'
agent-xlsx edit book.xlsx A3 '"=SUM(A1:A2)"'
```
Strings starting with `=` are formulas (use `--no-formula` to write literally).

**`insert <json>`** parallel dict for sparse writes:
```
agent-xlsx insert book.xlsx '{"A1":"name","B1":"age","A2":"Alice","B2":30}'
```

## Styling

```
agent-xlsx style book.xlsx A1:D1 --bold --bg '#FFEEDD' --color '#FF0000' \
    --align center --number-format '#,##0.00'
```
Only passed flags are applied. `--no-bold` turns off.

## Sizing

```
agent-xlsx resize-cols book.xlsx B:D 18
agent-xlsx resize-cols book.xlsx '*' --auto
agent-xlsx resize-rows book.xlsx 1:10 22
```

## Limits

No formula evaluation. No sheet add/rename/merge. No charts, images, comments, borders.

## Errors

Failures print JSON to stderr with `kind`: `io`, `xlsx`, `parse_range`, `bad_address`, `parse_json`, `sheet_not_found`, `shape_mismatch`, `other`.
