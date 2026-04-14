//! Cell value <-> JSON conversion. Centralised so `read`, `edit`, and `insert`
//! agree on how strings, numbers, booleans, and blanks are represented.
use serde_json::{Value, json};
use umya_spreadsheet::{Cell, CellValue};

use crate::error::{AppError, Result};

/// Convert a cell to a plain JSON scalar — the default "flat" read shape.
///
/// - numeric → JSON number
/// - bool    → JSON bool
/// - empty   → JSON null
/// - other   → JSON string (using the cell's display value)
pub fn cell_to_json(cv: &CellValue) -> Value {
    match cv.get_data_type() {
        "n" => cv
            .get_value_number()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        "b" => Value::Bool(cv.get_value().as_ref() == "TRUE"),
        // Empty cell, OR a formula cell with no cached value (umya does not
        // evaluate formulas). Fall back to the formula string so agents can
        // still see *something* useful.
        "" => {
            if cv.is_formula() {
                Value::String(format!("={}", cv.get_formula()))
            } else {
                Value::Null
            }
        }
        _ => Value::String(cv.get_value().into_owned()),
    }
}

/// Convert a cell to a verbose `{value, type, formula?}` object — the `--raw`
/// read shape. Useful when an agent needs type or formula info without
/// issuing a second query.
pub fn cell_to_json_raw(cell: &Cell) -> Value {
    let cv = cell.get_cell_value();
    let mut obj = json!({
        "value": cell_to_json(cv),
        "type": cv.get_data_type(),
    });
    if cv.is_formula() {
        obj["formula"] = Value::String(cv.get_formula().to_string());
    }
    obj
}

/// Apply a JSON scalar to a cell. Formulas (strings starting with `=`) are
/// written via `set_formula` when `allow_formula` is true.
pub fn set_cell_from_json(cell: &mut Cell, value: &Value, allow_formula: bool) -> Result<()> {
    match value {
        Value::Null => {
            cell.set_value_string("");
        }
        Value::Bool(b) => {
            cell.set_value_bool(*b);
        }
        Value::Number(n) => {
            let f = n.as_f64().ok_or_else(|| {
                AppError::Other(format!("non-finite number: {n}"))
            })?;
            cell.set_value_number(f);
        }
        Value::String(s) => {
            if allow_formula && s.starts_with('=') && s.len() > 1 {
                cell.set_formula(&s[1..]);
            } else {
                cell.set_value_string(s);
            }
        }
        _ => {
            return Err(AppError::Other(format!(
                "cell value must be scalar, got: {value}"
            )));
        }
    }
    Ok(())
}
