"""Generate input.xlsx and golden.xlsx for every task in tasks/.

Tasks are defined inline here so the generation logic is auditable in one
place. Each entry writes task.json + prompt.txt + input.xlsx + golden.xlsx.
"""
from __future__ import annotations
import json
from copy import copy
from pathlib import Path

from openpyxl import Workbook, load_workbook
from openpyxl.styles import Alignment, Font, PatternFill

ROOT = Path(__file__).parent
TASKS = ROOT / "tasks"


def write_task(name: str, prompt: str, build_input, build_golden, *, check_styles=None):
    d = TASKS / name
    d.mkdir(parents=True, exist_ok=True)
    meta = {"input": "book.xlsx", "golden": "golden.xlsx"}
    if check_styles:
        meta["check_styles"] = check_styles
    (d / "task.json").write_text(json.dumps(meta, indent=2))
    (d / "prompt.txt").write_text(prompt.strip() + "\n")
    wb = Workbook()
    build_input(wb)
    wb.save(d / "book.xlsx")
    wb2 = load_workbook(d / "book.xlsx")
    build_golden(wb2)
    wb2.save(d / "golden.xlsx")
    print(f"  wrote {d}")


# ---------- 1. edit_sparse ----------
def t_edit_sparse():
    rows = [
        ("Name", "Dept"),
        ("Alice", "Sales"),
        ("Bob", "Sales"),
        ("Carol", "Ops"),
        ("Evan", "Ops"),
    ]

    def inp(wb):
        ws = wb.active
        for r in rows: ws.append(r)

    def gold(wb):
        ws = wb.active
        ws["B3"] = "Eng"
        ws["A6"] = "Dana"; ws["B6"] = "Sales"

    write_task(
        "edit_sparse",
        "In book.xlsx, change Bob's Dept to \"Eng\", and add a new row for \"Dana\" in \"Sales\" below the existing data. Save in place.",
        inp, gold,
    )


# ---------- 2. edit_formula_totals ----------
def t_edit_formula_totals():
    import random; random.seed(0)
    items = [f"Item{i}" for i in range(1, 11)]

    def inp(wb):
        ws = wb.active
        ws.append(["Item", "Qty", "Price"])
        for it in items:
            ws.append([it, random.randint(1, 20), round(random.uniform(1, 50), 2)])

    def gold(wb):
        ws = wb.active
        ws["A13"] = "Total"
        ws["C13"] = "=SUMPRODUCT(B2:B11,C2:C11)"

    write_task(
        "edit_formula_totals",
        "In book.xlsx, add a row at row 13 with \"Total\" in A13 and a SUMPRODUCT formula in C13 that multiplies Qty (B2:B11) by Price (C2:C11) and sums. Save in place.",
        inp, gold,
    )


# ---------- 3. style_header ----------
def t_style_header():
    def inp(wb):
        ws = wb.active
        ws.append(["Name", "Region", "Revenue"])
        ws.append(["Acme", "EU", 120])
        ws.append(["Globex", "US", 340])

    def gold(wb):
        ws = wb.active
        for cell in ws[1]:
            cell.font = Font(bold=True, color="FFFFFF")
            cell.fill = PatternFill("solid", fgColor="1F3864")
            cell.alignment = Alignment(horizontal="center")

    write_task(
        "style_header",
        "In book.xlsx, style the header row (row 1) with bold white text on a navy background (#1F3864), centered. Save in place.",
        inp, gold, check_styles=["bold", "color", "bg"],
    )


# ---------- 4. bulk_filter_bold ----------
def t_bulk_filter_bold():
    import random; random.seed(1)
    statuses = ["open", "closed", "overdue"]

    def inp(wb):
        ws = wb.active
        ws.append(["ID", "Amount", "Status"])
        for i in range(1, 51):
            ws.append([i, random.randint(10, 500), random.choice(statuses)])

    def gold(wb):
        ws = wb.active
        for row in ws.iter_rows(min_row=2, max_row=51):
            if row[2].value == "overdue":
                for c in row:
                    c.font = Font(bold=True)

    write_task(
        "bulk_filter_bold",
        "In book.xlsx, find every data row (rows 2 onward) where the Status column equals \"overdue\" and make the entire row bold. Do not touch other rows. Save in place.",
        inp, gold, check_styles=["bold"],
    )


# ---------- 5. moving_avg ----------
def t_moving_avg():
    import random; random.seed(2)
    vals = [round(random.uniform(50, 150), 2) for _ in range(30)]

    def inp(wb):
        ws = wb.active
        ws.append(["Day", "Value", "MA7"])
        for i, v in enumerate(vals, 1):
            ws.append([i, v, None])

    def gold(wb):
        ws = wb.active
        for i in range(8, 32):  # rows 8..31 correspond to days 7..30
            window = [ws.cell(r, 2).value for r in range(i - 6, i + 1)]
            ws.cell(i, 3).value = round(sum(window) / 7, 6)
            ws.cell(i, 3).number_format = "0.00"

    write_task(
        "moving_avg",
        "In book.xlsx, column B contains 30 daily values (rows 2-31). Fill column C with the trailing 7-day moving average starting at row 8 (i.e. C8 = average of B2:B8, C9 = average of B3:B9, ..., C31 = average of B25:B31). Leave C2:C7 empty. Use number format \"0.00\" for the moving-average cells. Save in place.",
        inp, gold, check_styles=["number_format"],
    )


# ---------- 6. conditional_color ----------
def t_conditional_color():
    vals = [10, -5, 0, 22, -13, 4, -1, 8, -20, 15]

    def inp(wb):
        ws = wb.active
        ws.append(["Label", "Delta"])
        for i, v in enumerate(vals, 1):
            ws.append([f"row{i}", v])

    def gold(wb):
        ws = wb.active
        for r in range(2, 12):
            v = ws.cell(r, 2).value
            if v is None: continue
            if v < 0:
                ws.cell(r, 2).fill = PatternFill("solid", fgColor="FF9999")
            elif v > 0:
                ws.cell(r, 2).fill = PatternFill("solid", fgColor="99FF99")

    write_task(
        "conditional_color",
        "In book.xlsx, column B (rows 2-11) contains numbers. For each cell: if the value is negative, fill its background with #FF9999 (light red); if positive, fill with #99FF99 (light green); leave zeros unfilled. Save in place.",
        inp, gold, check_styles=["bg"],
    )


# ---------- 7. reorder_cols ----------
def t_reorder_cols():
    data = [
        ("Name", "Age", "City", "Email"),
        ("Alice", 30, "NYC", "a@x.com"),
        ("Bob", 25, "LA", "b@x.com"),
        ("Carol", 41, "SF", "c@x.com"),
        ("Dan", 22, "ATX", "d@x.com"),
    ]

    def inp(wb):
        ws = wb.active
        for r in data: ws.append(r)

    def gold(wb):
        ws = wb.active
        # target order: Email, Name, City, Age → col indices 4,1,3,2
        order = [4, 1, 3, 2]
        for r_idx, row in enumerate(data, 1):
            for new_col, src_col in enumerate(order, 1):
                ws.cell(r_idx, new_col).value = row[src_col - 1]

    write_task(
        "reorder_cols",
        "In book.xlsx, the columns are currently [Name, Age, City, Email]. Reorder them to [Email, Name, City, Age] — both the header and all data rows must move together. The sheet should end up with exactly 4 columns (A-D) in the new order. Save in place.",
        inp, gold,
    )


TASKS_ALL = [
    t_edit_sparse,
    t_edit_formula_totals,
    t_style_header,
    t_bulk_filter_bold,
    t_moving_avg,
    t_conditional_color,
    t_reorder_cols,
]


if __name__ == "__main__":
    TASKS.mkdir(exist_ok=True)
    for fn in TASKS_ALL:
        fn()
    print(f"seeded {len(TASKS_ALL)} tasks")
