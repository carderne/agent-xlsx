//! Workbook I/O helpers. Keeps callers out of umya's path/error types.
use std::path::{Path, PathBuf};

use umya_spreadsheet::{Spreadsheet, Worksheet};

use crate::error::{AppError, Result};

/// Open an existing xlsx. Thin wrapper that funnels umya's stringly-typed
/// error into [`AppError::Xlsx`].
pub fn open(path: &Path) -> Result<Spreadsheet> {
    umya_spreadsheet::reader::xlsx::read(path).map_err(|e| AppError::Xlsx(e.to_string()))
}

/// Save the workbook, either back to `path` or to `output` if given.
pub fn save(book: &Spreadsheet, path: &Path, output: Option<&PathBuf>) -> Result<PathBuf> {
    let dst = output.map(|p| p.as_path()).unwrap_or(path).to_path_buf();
    umya_spreadsheet::writer::xlsx::write(book, &dst)
        .map_err(|e| AppError::Xlsx(e.to_string()))?;
    Ok(dst)
}

/// Resolve a sheet selector (name or 0-based index string) to a worksheet.
/// `None` means "the first sheet" so every command has a sane default.
pub fn sheet<'a>(book: &'a mut Spreadsheet, sel: Option<&str>) -> Result<&'a mut Worksheet> {
    match sel {
        None => book
            .get_sheet_mut(&0)
            .ok_or_else(|| AppError::SheetNotFound("0".into())),
        Some(s) => {
            // Numeric selector wins when the string parses as an integer;
            // otherwise treat as a sheet name.
            if let Ok(ix) = s.parse::<usize>() {
                book.get_sheet_mut(&ix)
                    .ok_or_else(|| AppError::SheetNotFound(s.to_string()))
            } else {
                book.get_sheet_by_name_mut(s)
                    .ok_or_else(|| AppError::SheetNotFound(s.to_string()))
            }
        }
    }
}
