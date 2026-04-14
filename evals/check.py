"""Diff two xlsx files cell-by-cell. Returns list of mismatch strings."""
from __future__ import annotations
from openpyxl import load_workbook
from openpyxl.cell.cell import Cell

FLOAT_TOL = 1e-6


def _val(c: Cell):
    return c.value


def _norm_color(rgb):
    if not rgb or not isinstance(rgb, str):
        return None
    s = rgb.upper()
    if len(s) == 8:
        s = s[2:]  # strip alpha
    if s in {"000000", "FFFFFF"} and rgb.startswith("00"):
        return None
    return s


def _style(c: Cell) -> dict:
    f = c.font
    fill = c.fill
    bg = None
    if fill and fill.fgColor and fill.fgColor.type == "rgb":
        bg = _norm_color(fill.fgColor.rgb)
        if bg == "000000" and (fill.patternType or "none") == "none":
            bg = None
    color = _norm_color(f.color.rgb) if (f and f.color and f.color.type == "rgb") else None
    return {
        "bold": bool(f.bold) if f else False,
        "italic": bool(f.italic) if f else False,
        "color": color,
        "bg": bg,
        "number_format": c.number_format or "General",
    }


def _eq_val(a, b) -> bool:
    if a is None and b is None:
        return True
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return abs(a - b) <= FLOAT_TOL * max(1.0, abs(a), abs(b))
    return a == b


def _eq_style(a: dict, b: dict, keys: list[str]) -> bool:
    return all(a.get(k) == b.get(k) for k in keys)


def diff(
    actual_path: str,
    golden_path: str,
    *,
    check_styles: list[str] | None = None,
    sheets: list[str] | None = None,
) -> list[str]:
    """check_styles: subset of [bold, italic, color, bg, number_format]."""
    wa = load_workbook(actual_path, data_only=False)
    wg = load_workbook(golden_path, data_only=False)
    mism: list[str] = []
    sheet_names = sheets or wg.sheetnames
    for name in sheet_names:
        if name not in wa.sheetnames:
            mism.append(f"[{name}] sheet missing in actual")
            continue
        sa, sg = wa[name], wg[name]
        max_row = max(sa.max_row, sg.max_row)
        max_col = max(sa.max_column, sg.max_column)
        for r in range(1, max_row + 1):
            for c in range(1, max_col + 1):
                ca, cg = sa.cell(r, c), sg.cell(r, c)
                if not _eq_val(_val(ca), _val(cg)):
                    mism.append(
                        f"[{name}] {ca.coordinate} value: actual={_val(ca)!r} golden={_val(cg)!r}"
                    )
                if check_styles:
                    sa_sty, sg_sty = _style(ca), _style(cg)
                    if not _eq_style(sa_sty, sg_sty, check_styles):
                        diffs = {k: (sa_sty.get(k), sg_sty.get(k)) for k in check_styles if sa_sty.get(k) != sg_sty.get(k)}
                        mism.append(f"[{name}] {ca.coordinate} style: {diffs}")
    return mism


if __name__ == "__main__":
    import sys, json
    actual, golden = sys.argv[1], sys.argv[2]
    styles = sys.argv[3].split(",") if len(sys.argv) > 3 and sys.argv[3] else None
    print(json.dumps(diff(actual, golden, check_styles=styles), indent=2))
