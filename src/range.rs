//! A1-notation range parsing.
//!
//! Accepts four shapes:
//! - `A1`          → single cell
//! - `A1:C10`      → rectangle
//! - `B:B`, `B:D`  → whole column(s); row bounds come from the sheet
//! - `3:3`, `3:10` → whole row(s); col bounds come from the sheet
//!
//! Parsing alone yields a [`RangeSpec`] with optional bounds. Call
//! [`RangeSpec::resolve`] against a sheet to fill in missing bounds using the
//! sheet's highest used row/column.
use crate::error::{AppError, Result};
use umya_spreadsheet::helper::coordinate::index_from_coordinate;

/// Parsed A1 range with possibly open bounds.
///
/// `None` on `start_row`/`end_row` means "unbounded rows" (e.g. `B:B`),
/// and likewise for columns (e.g. `3:3`).
#[derive(Debug, Clone, Copy)]
pub struct RangeSpec {
    pub start_col: Option<u32>,
    pub start_row: Option<u32>,
    pub end_col: Option<u32>,
    pub end_row: Option<u32>,
}

/// Fully resolved range; every bound is concrete.
#[derive(Debug, Clone, Copy)]
pub struct Range {
    pub start_col: u32,
    pub start_row: u32,
    pub end_col: u32,
    pub end_row: u32,
}

impl Range {
    pub fn rows(&self) -> u32 {
        self.end_row - self.start_row + 1
    }
    pub fn cols(&self) -> u32 {
        self.end_col - self.start_col + 1
    }
    pub fn is_single(&self) -> bool {
        self.rows() == 1 && self.cols() == 1
    }
}

/// Parse an A1 range string into a [`RangeSpec`].
///
/// ```ignore
/// let r = parse("A1:C10").unwrap();
/// assert_eq!(r.start_col, Some(1));
/// assert_eq!(r.end_row,   Some(10));
/// ```
pub fn parse(s: &str) -> Result<RangeSpec> {
    let s = s.trim();
    if s.is_empty() {
        return Err(AppError::ParseRange("empty range".into()));
    }

    let (left, right) = match s.split_once(':') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };

    let (lc, lr) = parse_addr(left)?;
    let spec = match right {
        None => {
            // A1 → cell. "B" → single-col range (rows open). "3" → single-row
            // range (cols open). This lets `resize-cols A` and
            // `resize-rows 3` work the same way as `A:A` / `3:3`.
            RangeSpec {
                start_col: lc,
                start_row: lr,
                end_col: lc,
                end_row: lr,
            }
        }
        Some(right) => {
            let (rc, rr) = parse_addr(right)?;
            // Either both sides are cells, or both sides are pure-col / pure-row.
            match (lc, lr, rc, rr) {
                (Some(_), Some(_), Some(_), Some(_)) => RangeSpec {
                    start_col: lc,
                    start_row: lr,
                    end_col: rc,
                    end_row: rr,
                },
                (Some(_), None, Some(_), None) => RangeSpec {
                    start_col: lc,
                    start_row: None,
                    end_col: rc,
                    end_row: None,
                },
                (None, Some(_), None, Some(_)) => RangeSpec {
                    start_col: None,
                    start_row: lr,
                    end_col: None,
                    end_row: rr,
                },
                _ => {
                    return Err(AppError::ParseRange(format!(
                        "mixed or incomplete range: '{s}'"
                    )));
                }
            }
        }
    };
    Ok(spec)
}

/// Parse a single A1 address fragment ("A1", "B", "3") into (col, row).
fn parse_addr(s: &str) -> Result<(Option<u32>, Option<u32>)> {
    let s = s.trim();
    if s.is_empty() {
        return Err(AppError::BadAddress("empty address".into()));
    }
    let (col, row, _, _) = index_from_coordinate(s);
    if col.is_none() && row.is_none() {
        return Err(AppError::BadAddress(format!("unparseable address '{s}'")));
    }
    Ok((col, row))
}

impl RangeSpec {
    /// Fill in missing bounds using the sheet's used area. For an empty sheet,
    /// `highest_column_and_row` returns `(0, 0)`; we clamp up to `1` so a
    /// `B:B`-style request on an empty sheet still covers at least one row.
    pub fn resolve(self, sheet: &umya_spreadsheet::Worksheet) -> Range {
        let (hc, hr) = sheet.get_highest_column_and_row();
        let hc = hc.max(1);
        let hr = hr.max(1);
        Range {
            start_col: self.start_col.unwrap_or(1),
            start_row: self.start_row.unwrap_or(1),
            end_col: self.end_col.unwrap_or(hc),
            end_row: self.end_row.unwrap_or(hr),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_cell() {
        let r = parse("A1").unwrap();
        assert_eq!(r.start_col, Some(1));
        assert_eq!(r.start_row, Some(1));
        assert_eq!(r.end_col, Some(1));
        assert_eq!(r.end_row, Some(1));
    }

    #[test]
    fn parses_rect() {
        let r = parse("B2:D5").unwrap();
        assert_eq!((r.start_col, r.start_row), (Some(2), Some(2)));
        assert_eq!((r.end_col, r.end_row), (Some(4), Some(5)));
    }

    #[test]
    fn parses_col_range() {
        let r = parse("B:D").unwrap();
        assert_eq!(r.start_col, Some(2));
        assert_eq!(r.start_row, None);
    }

    #[test]
    fn parses_row_range() {
        let r = parse("3:10").unwrap();
        assert_eq!(r.start_row, Some(3));
        assert_eq!(r.start_col, None);
    }

    #[test]
    fn rejects_mixed() {
        assert!(parse("A:3").is_err());
        assert!(parse("A1:B").is_err());
    }
}
