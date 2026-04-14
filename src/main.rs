//! Binary entry point. Delegates to `commands::*` and, on failure, prints a
//! single JSON line to stderr with a stable `kind` tag.
mod book;
mod cell;
mod cli;
mod commands;
mod error;
mod range;

use std::process::ExitCode;

use clap::Parser;
use serde_json::json;

use crate::{
    cli::{Cli, Command},
    error::{AppError, Result},
};

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", json!({"error": e.to_string(), "kind": e.kind()}));
            ExitCode::from(match e {
                AppError::Io(_) | AppError::Xlsx(_) => 1,
                _ => 1,
            })
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Create { path } => commands::create(&path),
        Command::ListSheets { path, pretty } => commands::list_sheets(&path, pretty),
        Command::Read {
            path,
            range,
            sheet,
            raw,
            pretty,
        } => commands::read(&path, &range, &sheet, raw, pretty),
        Command::Edit {
            path,
            range,
            values,
            sheet,
            output,
            no_formula,
        } => commands::edit(&path, &range, &values, &sheet, &output, no_formula),
        Command::Insert {
            path,
            data,
            sheet,
            output,
            no_formula,
        } => commands::insert(&path, &data, &sheet, &output, no_formula),
        Command::Style {
            path,
            range,
            sheet,
            output,
            style,
        } => commands::style(&path, &range, &sheet, &output, &style),
        Command::ResizeCols {
            path,
            cols,
            width,
            sheet,
            output,
            auto,
        } => commands::resize_cols(&path, &cols, width, &sheet, &output, auto),
        Command::ResizeRows {
            path,
            rows,
            height,
            sheet,
            output,
        } => commands::resize_rows(&path, &rows, height, &sheet, &output),
    }
}
