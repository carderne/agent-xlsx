# openpyxl / pandas approach

Use Python with `openpyxl` (and optionally `pandas`) to read and edit `.xlsx` files. The environment has `uv` available.

Run Python with openpyxl via:
```
uv run --with openpyxl python - <<'PY'
from openpyxl import load_workbook
wb = load_workbook("book.xlsx")
ws = wb.active
print(ws["A1"].value)
PY
```

Or write to a script file first, then `uv run --with openpyxl python script.py`.

## Reading

```python
from openpyxl import load_workbook
wb = load_workbook("book.xlsx", data_only=False)  # formula strings
ws = wb["Sheet1"]  # or wb.active
ws["A1"].value
[c.value for c in ws["B"]]
[[c.value for c in row] for row in ws["A1:C10"]]
```

`data_only=True` returns cached values (may be None if file wasn't opened in Excel).

## Writing values and formulas

```python
ws["A1"] = "hello"
ws["B2"] = 42
ws["C3"] = "=SUM(A1:A2)"   # leading '=' ⇒ formula
wb.save("book.xlsx")
```

## Styling

```python
from openpyxl.styles import Font, PatternFill, Alignment
ws["A1"].font = Font(bold=True, color="FFFFFF")
ws["A1"].fill = PatternFill("solid", fgColor="1F3864")
ws["A1"].alignment = Alignment(horizontal="center")
ws["B2"].number_format = "#,##0.00"
```

## Sizing

```python
ws.column_dimensions["B"].width = 18
ws.row_dimensions[1].height = 22
```

## Notes

- Save explicitly with `wb.save(path)`.
- openpyxl does not evaluate formulas — a newly-written formula has no cached value until Excel opens it.
- For bulk tabular transforms, `pandas.read_excel` / `to_excel` (uses openpyxl) is often shorter.
