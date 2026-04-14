//! Implementation of each CLI subcommand. Each function is small and
//! self-contained so tracing `main -> Command::Foo` to behaviour is easy.
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use umya_spreadsheet::{
    HorizontalAlignmentValues, Style, VerticalAlignmentValues, Worksheet,
    helper::coordinate::string_from_column_index,
};

use crate::{
    book,
    cell::{cell_to_json, cell_to_json_raw, set_cell_from_json},
    cli::{OutputFlag, SheetFlag, StyleFlags},
    error::{AppError, Result},
    range::{self, Range},
};

// ---------------------------------------------------------------------------
// create
// ---------------------------------------------------------------------------

pub fn create(path: &Path) -> Result<()> {
    let book = umya_spreadsheet::new_file();
    umya_spreadsheet::writer::xlsx::write(&book, path)
        .map_err(|e| AppError::Xlsx(e.to_string()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// list-sheets
// ---------------------------------------------------------------------------

pub fn list_sheets(path: &Path, pretty: bool) -> Result<()> {
    let book = book::open(path)?;
    let items: Vec<Value> = book
        .get_sheet_collection_no_check()
        .iter()
        .enumerate()
        .map(|(i, s)| json!({"index": i, "name": s.get_name()}))
        .collect();
    print_json(&Value::Array(items), pretty);
    Ok(())
}

// ---------------------------------------------------------------------------
// read
// ---------------------------------------------------------------------------

pub fn read(
    path: &Path,
    range_str: &str,
    sheet: &SheetFlag,
    raw: bool,
    pretty: bool,
) -> Result<()> {
    let mut book = book::open(path)?;
    let ws = book::sheet(&mut book, sheet.worksheet.as_deref())?;
    let range = range::parse(range_str)?.resolve(ws);

    // Single cell → scalar / raw object (no wrapping array).
    if range.is_single() {
        let val = read_one(ws, range.start_col, range.start_row, raw);
        print_json(&val, pretty);
        return Ok(());
    }

    // 1D → flat array; 2D → array of row arrays.
    let is_row = range.rows() == 1;
    let is_col = range.cols() == 1;
    let out = if is_row || is_col {
        let mut arr = Vec::new();
        for r in range.start_row..=range.end_row {
            for c in range.start_col..=range.end_col {
                arr.push(read_one(ws, c, r, raw));
            }
        }
        Value::Array(arr)
    } else {
        let mut rows = Vec::new();
        for r in range.start_row..=range.end_row {
            let mut row = Vec::new();
            for c in range.start_col..=range.end_col {
                row.push(read_one(ws, c, r, raw));
            }
            rows.push(Value::Array(row));
        }
        Value::Array(rows)
    };
    print_json(&out, pretty);
    Ok(())
}

/// Read a single cell into a JSON value, in either plain or raw shape.
fn read_one(ws: &Worksheet, col: u32, row: u32, raw: bool) -> Value {
    if raw {
        match ws.get_cell((col, row)) {
            Some(c) => cell_to_json_raw(c),
            None => json!({"value": Value::Null, "type": ""}),
        }
    } else {
        cell_to_json(ws.get_cell_value((col, row)))
    }
}

// ---------------------------------------------------------------------------
// edit
// ---------------------------------------------------------------------------

pub fn edit(
    path: &Path,
    range_str: &str,
    values_json: &str,
    sheet: &SheetFlag,
    output: &OutputFlag,
    no_formula: bool,
) -> Result<()> {
    let values: Value = serde_json::from_str(values_json)?;
    let mut book = book::open(path)?;
    let ws = book::sheet(&mut book, sheet.worksheet.as_deref())?;
    let range = range::parse(range_str)?.resolve(ws);
    apply_values(ws, &range, &values, !no_formula)?;
    let saved = book::save(&book, path, output.output.as_ref())?;
    print_ok(&saved);
    Ok(())
}

/// Write `values` (scalar, 1D, or 2D) into `range`. Scalars are broadcast to
/// every cell in the range. 1D arrays are allowed only for 1D ranges; 2D
/// arrays must exactly match the rect.
fn apply_values(
    ws: &mut Worksheet,
    range: &Range,
    values: &Value,
    allow_formula: bool,
) -> Result<()> {
    let rows = range.rows();
    let cols = range.cols();

    // Scalar → broadcast to every cell.
    if !values.is_array() {
        for r in range.start_row..=range.end_row {
            for c in range.start_col..=range.end_col {
                set_cell_from_json(ws.get_cell_mut((c, r)), values, allow_formula)?;
            }
        }
        return Ok(());
    }

    let arr = values.as_array().unwrap();
    let is_2d = arr.first().map(|v| v.is_array()).unwrap_or(false);

    if is_2d {
        if arr.len() as u32 != rows {
            return Err(AppError::ShapeMismatch(format!(
                "values has {} rows but range has {rows}",
                arr.len()
            )));
        }
        for (i, row_val) in arr.iter().enumerate() {
            let row_arr = row_val.as_array().ok_or_else(|| {
                AppError::ShapeMismatch("mixed 1D/2D values".into())
            })?;
            if row_arr.len() as u32 != cols {
                return Err(AppError::ShapeMismatch(format!(
                    "row {i} has {} cols but range has {cols}",
                    row_arr.len()
                )));
            }
            for (j, v) in row_arr.iter().enumerate() {
                let c = range.start_col + j as u32;
                let r = range.start_row + i as u32;
                set_cell_from_json(ws.get_cell_mut((c, r)), v, allow_formula)?;
            }
        }
    } else {
        // 1D: must line up with either a single row or a single column.
        let len = arr.len() as u32;
        if rows == 1 && len == cols {
            for (j, v) in arr.iter().enumerate() {
                let c = range.start_col + j as u32;
                set_cell_from_json(ws.get_cell_mut((c, range.start_row)), v, allow_formula)?;
            }
        } else if cols == 1 && len == rows {
            for (i, v) in arr.iter().enumerate() {
                let r = range.start_row + i as u32;
                set_cell_from_json(ws.get_cell_mut((range.start_col, r)), v, allow_formula)?;
            }
        } else {
            return Err(AppError::ShapeMismatch(format!(
                "1D values length {len} doesn't match range {rows}x{cols}"
            )));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// insert
// ---------------------------------------------------------------------------

pub fn insert(
    path: &Path,
    data_json: &str,
    sheet: &SheetFlag,
    output: &OutputFlag,
    no_formula: bool,
) -> Result<()> {
    let data: Value = serde_json::from_str(data_json)?;
    let obj = data
        .as_object()
        .ok_or_else(|| AppError::Other("insert data must be a JSON object".into()))?;

    let mut book = book::open(path)?;
    let ws = book::sheet(&mut book, sheet.worksheet.as_deref())?;
    for (addr, value) in obj {
        let spec = range::parse(addr)?;
        if spec.start_col != spec.end_col || spec.start_row != spec.end_row {
            return Err(AppError::BadAddress(format!(
                "insert key must be a single cell: '{addr}'"
            )));
        }
        let c = spec.start_col.ok_or_else(|| {
            AppError::BadAddress(format!("missing column in '{addr}'"))
        })?;
        let r = spec.start_row.ok_or_else(|| {
            AppError::BadAddress(format!("missing row in '{addr}'"))
        })?;
        set_cell_from_json(ws.get_cell_mut((c, r)), value, !no_formula)?;
    }
    let saved = book::save(&book, path, output.output.as_ref())?;
    print_ok(&saved);
    Ok(())
}

// ---------------------------------------------------------------------------
// style
// ---------------------------------------------------------------------------

pub fn style(
    path: &Path,
    range_str: &str,
    sheet: &SheetFlag,
    output: &OutputFlag,
    flags: &StyleFlags,
) -> Result<()> {
    let mut book = book::open(path)?;
    let ws = book::sheet(&mut book, sheet.worksheet.as_deref())?;
    let range = range::parse(range_str)?.resolve(ws);

    for r in range.start_row..=range.end_row {
        for c in range.start_col..=range.end_col {
            let st = ws.get_style_mut((c, r));
            apply_style(st, flags)?;
        }
    }
    let saved = book::save(&book, path, output.output.as_ref())?;
    print_ok(&saved);
    Ok(())
}

/// Mutate `style` in place based on whichever flags were provided. Missing
/// flags leave the existing attribute untouched.
fn apply_style(style: &mut Style, f: &StyleFlags) -> Result<()> {
    let font = style.get_font_mut();
    if let Some(name) = &f.font {
        font.set_name(name.clone());
    }
    if let Some(size) = f.font_size {
        font.set_size(size);
    }
    if f.bold {
        font.set_bold(true);
    } else if f.no_bold {
        font.set_bold(false);
    }
    if f.italic {
        font.set_italic(true);
    } else if f.no_italic {
        font.set_italic(false);
    }
    if f.underline {
        font.set_underline("single");
    } else if f.no_underline {
        font.set_underline("none");
    }
    if let Some(c) = &f.color {
        font.get_color_mut().set_argb(to_argb(c));
    }
    if let Some(c) = &f.bg {
        style.set_background_color_solid(to_argb(c));
    }
    if f.align.is_some() || f.valign.is_some() {
        let align = style.get_alignment_mut();
        if let Some(a) = &f.align {
            align.set_horizontal(parse_halign(a)?);
        }
        if let Some(v) = &f.valign {
            align.set_vertical(parse_valign(v)?);
        }
    }
    if let Some(fmt) = &f.number_format {
        style
            .get_number_format_mut()
            .set_format_code(fmt.clone());
    }
    Ok(())
}

/// Normalise `#RRGGBB` / `RRGGBB` into 8-char ARGB (`FFRRGGBB`) that umya's
/// `Color::set_argb` expects.
fn to_argb(s: &str) -> String {
    let hex = s.trim_start_matches('#');
    if hex.len() == 6 {
        format!("FF{}", hex.to_uppercase())
    } else {
        hex.to_uppercase()
    }
}

fn parse_halign(s: &str) -> Result<HorizontalAlignmentValues> {
    Ok(match s.to_ascii_lowercase().as_str() {
        "left" => HorizontalAlignmentValues::Left,
        "center" | "centre" => HorizontalAlignmentValues::Center,
        "right" => HorizontalAlignmentValues::Right,
        "justify" => HorizontalAlignmentValues::Justify,
        _ => return Err(AppError::Other(format!("unknown align: {s}"))),
    })
}

fn parse_valign(s: &str) -> Result<VerticalAlignmentValues> {
    Ok(match s.to_ascii_lowercase().as_str() {
        "top" => VerticalAlignmentValues::Top,
        "middle" | "center" | "centre" => VerticalAlignmentValues::Center,
        "bottom" => VerticalAlignmentValues::Bottom,
        _ => return Err(AppError::Other(format!("unknown valign: {s}"))),
    })
}

// ---------------------------------------------------------------------------
// resize-cols / resize-rows
// ---------------------------------------------------------------------------

pub fn resize_cols(
    path: &Path,
    cols: &str,
    width: Option<f64>,
    sheet: &SheetFlag,
    output: &OutputFlag,
    auto: bool,
) -> Result<()> {
    if !auto && width.is_none() {
        return Err(AppError::Other(
            "resize-cols requires <width> or --auto".into(),
        ));
    }

    let mut book = book::open(path)?;
    let ws = book::sheet(&mut book, sheet.worksheet.as_deref())?;
    let (start, end) = resolve_col_span(ws, cols)?;

    for n in start..=end {
        let letter = string_from_column_index(&n);
        let col = ws.get_column_dimension_mut(&letter);
        if auto {
            col.set_auto_width(true);
        } else if let Some(w) = width {
            col.set_width(w);
        }
    }
    let saved = book::save(&book, path, output.output.as_ref())?;
    print_ok(&saved);
    Ok(())
}

pub fn resize_rows(
    path: &Path,
    rows: &str,
    height: f64,
    sheet: &SheetFlag,
    output: &OutputFlag,
) -> Result<()> {
    let mut book = book::open(path)?;
    let ws = book::sheet(&mut book, sheet.worksheet.as_deref())?;
    let (start, end) = resolve_row_span(ws, rows)?;
    for r in start..=end {
        ws.get_row_dimension_mut(&r).set_height(height);
    }
    let saved = book::save(&book, path, output.output.as_ref())?;
    print_ok(&saved);
    Ok(())
}

/// Parse `"B"`, `"B:D"`, or `"*"` into a column-index span.
fn resolve_col_span(ws: &Worksheet, s: &str) -> Result<(u32, u32)> {
    if s == "*" {
        let hc = ws.get_highest_column().max(1);
        return Ok((1, hc));
    }
    let spec = range::parse(s)?;
    let start = spec.start_col.ok_or_else(|| {
        AppError::ParseRange(format!("expected column(s), got '{s}'"))
    })?;
    let end = spec.end_col.unwrap_or(start);
    Ok((start, end))
}

fn resolve_row_span(ws: &Worksheet, s: &str) -> Result<(u32, u32)> {
    if s == "*" {
        let hr = ws.get_highest_row().max(1);
        return Ok((1, hr));
    }
    let spec = range::parse(s)?;
    let start = spec.start_row.ok_or_else(|| {
        AppError::ParseRange(format!("expected row(s), got '{s}'"))
    })?;
    let end = spec.end_row.unwrap_or(start);
    Ok((start, end))
}

// ---------------------------------------------------------------------------
// output helpers
// ---------------------------------------------------------------------------

fn print_json(v: &Value, pretty: bool) {
    let s = if pretty {
        serde_json::to_string_pretty(v).unwrap()
    } else {
        serde_json::to_string(v).unwrap()
    };
    println!("{s}");
}

fn print_ok(path: &PathBuf) {
    println!("{}", json!({"ok": true, "path": path}));
}
