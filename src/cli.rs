//! clap command surface. See `plan.md` for the full API contract.
use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "agent-xlsx",
    about = "Small agent-friendly CLI for reading and editing .xlsx files"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create an empty xlsx file.
    Create { path: PathBuf },

    /// Print worksheet names and indices as JSON.
    ListSheets {
        path: PathBuf,
        #[arg(long)]
        pretty: bool,
    },

    /// Read a cell or range; print JSON.
    Read {
        path: PathBuf,
        range: String,
        #[command(flatten)]
        sheet: SheetFlag,
        /// Emit `{value, type, formula?}` per cell instead of a plain scalar.
        #[arg(long)]
        raw: bool,
        #[arg(long)]
        pretty: bool,
    },

    /// Write a scalar, 1D array, or 2D array to a range.
    Edit {
        path: PathBuf,
        range: String,
        /// JSON value: scalar, `[..]`, or `[[..],[..]]`.
        values: String,
        #[command(flatten)]
        sheet: SheetFlag,
        #[command(flatten)]
        output: OutputFlag,
        /// Do not interpret strings starting with `=` as formulas.
        #[arg(long)]
        no_formula: bool,
    },

    /// Apply a JSON `{"A1": value, ...}` map of cell writes.
    Insert {
        path: PathBuf,
        /// JSON object mapping A1 addresses to values.
        data: String,
        #[command(flatten)]
        sheet: SheetFlag,
        #[command(flatten)]
        output: OutputFlag,
        #[arg(long)]
        no_formula: bool,
    },

    /// Set font / fill / alignment / number-format for a range.
    Style {
        path: PathBuf,
        range: String,
        #[command(flatten)]
        sheet: SheetFlag,
        #[command(flatten)]
        output: OutputFlag,
        #[command(flatten)]
        style: StyleFlags,
    },

    /// Set column widths. `cols` is `B`, `B:D`, or `*` for all used cols.
    ResizeCols {
        path: PathBuf,
        cols: String,
        /// Width in Excel column-width units. Required unless `--auto`.
        width: Option<f64>,
        #[command(flatten)]
        sheet: SheetFlag,
        #[command(flatten)]
        output: OutputFlag,
        /// Set auto-width instead of an explicit width.
        #[arg(long)]
        auto: bool,
    },

    /// Set row heights. `rows` is `3`, `3:10`, or `*` for all used rows.
    ResizeRows {
        path: PathBuf,
        rows: String,
        /// Height in points.
        height: f64,
        #[command(flatten)]
        sheet: SheetFlag,
        #[command(flatten)]
        output: OutputFlag,
    },
}

/// Worksheet selector, shared across every sheet-touching command.
#[derive(clap::Args, Clone)]
pub struct SheetFlag {
    /// Worksheet name or 0-based index. Defaults to the first sheet.
    #[arg(short = 'w', long = "worksheet")]
    pub worksheet: Option<String>,
}

/// Write destination: in-place (default) or to `-o/--output`.
#[derive(clap::Args, Clone)]
pub struct OutputFlag {
    #[arg(short = 'o', long)]
    pub output: Option<PathBuf>,
}

/// All optional style attributes. Only set fields are applied.
#[derive(clap::Args, Clone, Default)]
pub struct StyleFlags {
    #[arg(long)]
    pub font: Option<String>,
    #[arg(long)]
    pub font_size: Option<f64>,
    #[arg(long)]
    pub bold: bool,
    #[arg(long)]
    pub no_bold: bool,
    #[arg(long)]
    pub italic: bool,
    #[arg(long)]
    pub no_italic: bool,
    #[arg(long)]
    pub underline: bool,
    #[arg(long)]
    pub no_underline: bool,
    /// Font color, `#RRGGBB` or `RRGGBB`.
    #[arg(long)]
    pub color: Option<String>,
    /// Background fill color, `#RRGGBB` or `RRGGBB`.
    #[arg(long)]
    pub bg: Option<String>,
    /// Horizontal alignment: left|center|right.
    #[arg(long)]
    pub align: Option<String>,
    /// Vertical alignment: top|middle|bottom.
    #[arg(long)]
    pub valign: Option<String>,
    /// Excel number format code, e.g. `0.00`, `#,##0`, `yyyy-mm-dd`.
    #[arg(long)]
    pub number_format: Option<String>,
}
