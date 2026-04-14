//! End-to-end tests. Each test spawns the compiled binary and asserts on
//! stdout / stderr / exit code. A shared `Fixture` creates a workbook in a
//! tempdir; tests do not share state.
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use tempfile::TempDir;

/// Absolute path of the compiled binary, injected by Cargo.
const BIN: &str = env!("CARGO_BIN_EXE_agent-xlsx");

/// One-off test workbook in a tempdir. Drops the dir on test exit.
struct Fixture {
    _dir: TempDir,
    path: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.xlsx");
        run_ok(&[], "create", &[path.to_str().unwrap()]);
        Self { _dir: dir, path }
    }

    fn path_str(&self) -> &str {
        self.path.to_str().unwrap()
    }
}

/// Run `agent-xlsx <subcommand> <args...>` and return the captured Output.
fn run(subcommand: &str, args: &[&str]) -> Output {
    let mut cmd = Command::new(BIN);
    cmd.arg(subcommand).args(args);
    cmd.output().expect("failed to spawn binary")
}

/// Run a successful invocation and return stdout as a String.
/// `_leading` is unused — reserved for future global flags before the verb.
fn run_ok(_leading: &[&str], subcommand: &str, args: &[&str]) -> String {
    let out = run(subcommand, args);
    assert!(
        out.status.success(),
        "expected success; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// Run expecting a failure; returns (stderr JSON, exit code).
fn run_err(subcommand: &str, args: &[&str]) -> (Value, i32) {
    let out = run(subcommand, args);
    assert!(!out.status.success(), "expected failure, got success");
    let stderr = String::from_utf8(out.stderr).unwrap();
    let json: Value = serde_json::from_str(stderr.trim()).unwrap_or_else(|_| {
        panic!("stderr was not JSON: {stderr}");
    });
    (json, out.status.code().unwrap_or(-1))
}

/// Parse the trimmed stdout of `run_ok` as JSON.
fn parse_json(s: &str) -> Value {
    serde_json::from_str(s.trim()).unwrap()
}

// ---------------------------------------------------------------------------
// create / list-sheets
// ---------------------------------------------------------------------------

#[test]
fn create_makes_a_valid_xlsx() {
    let fx = Fixture::new();
    assert!(Path::new(&fx.path).exists());
    // umya can read it back → it's valid.
    let out = run_ok(&[], "list-sheets", &[fx.path_str()]);
    assert_eq!(parse_json(&out), json!([{"index": 0, "name": "Sheet1"}]));
}

// ---------------------------------------------------------------------------
// edit / read round-trip
// ---------------------------------------------------------------------------

#[test]
fn edit_single_cell_and_read_scalar() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1", "\"hello\""]);
    let out = run_ok(&[], "read", &[fx.path_str(), "A1"]);
    assert_eq!(parse_json(&out), json!("hello"));
}

#[test]
fn edit_1d_row_reads_as_flat_array() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "B1:D1", "[10, 20, 30]"]);
    let out = run_ok(&[], "read", &[fx.path_str(), "B1:D1"]);
    assert_eq!(parse_json(&out), json!([10.0, 20.0, 30.0]));
}

#[test]
fn edit_1d_col_reads_as_flat_array() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1:A3", "[1, 2, 3]"]);
    let out = run_ok(&[], "read", &[fx.path_str(), "A1:A3"]);
    assert_eq!(parse_json(&out), json!([1.0, 2.0, 3.0]));
}

#[test]
fn edit_2d_rect_reads_as_nested_array() {
    let fx = Fixture::new();
    run_ok(
        &[],
        "edit",
        &[fx.path_str(), "A1:C2", "[[1,2,3],[4,5,6]]"],
    );
    let out = run_ok(&[], "read", &[fx.path_str(), "A1:C2"]);
    assert_eq!(parse_json(&out), json!([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]));
}

#[test]
fn edit_scalar_broadcasts_across_range() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1:B2", "7"]);
    let out = run_ok(&[], "read", &[fx.path_str(), "A1:B2"]);
    assert_eq!(parse_json(&out), json!([[7.0, 7.0], [7.0, 7.0]]));
}

#[test]
fn edit_preserves_types() {
    // null currently round-trips as "" (an empty string cell), not JSON null,
    // because we write via `set_value_string("")`. Pinning this as the current
    // contract — if we ever clear cells properly, flip the expectation.
    let fx = Fixture::new();
    run_ok(
        &[],
        "edit",
        &[fx.path_str(), "A1:D1", "[\"s\", 3.5, true, null]"],
    );
    let out = run_ok(&[], "read", &[fx.path_str(), "A1:D1"]);
    assert_eq!(parse_json(&out), json!(["s", 3.5, true, ""]));
}

// ---------------------------------------------------------------------------
// formulas
// ---------------------------------------------------------------------------

#[test]
fn formula_roundtrips_as_string_in_plain_read() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1:A2", "[1, 2]"]);
    run_ok(&[], "edit", &[fx.path_str(), "A3", "\"=SUM(A1:A2)\""]);
    let out = run_ok(&[], "read", &[fx.path_str(), "A3"]);
    assert_eq!(parse_json(&out), json!("=SUM(A1:A2)"));
}

#[test]
fn formula_shows_in_raw_mode() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1", "\"=1+1\""]);
    let out = run_ok(&[], "read", &[fx.path_str(), "A1", "--raw"]);
    let v = parse_json(&out);
    assert_eq!(v["formula"], json!("1+1"));
}

#[test]
fn no_formula_flag_writes_literal_string() {
    let fx = Fixture::new();
    run_ok(
        &[],
        "edit",
        &[fx.path_str(), "A1", "\"=SUM(A1:A2)\"", "--no-formula"],
    );
    let out = run_ok(&[], "read", &[fx.path_str(), "A1"]);
    assert_eq!(parse_json(&out), json!("=SUM(A1:A2)"));
    // But --raw should show it is NOT a formula this time.
    let raw = parse_json(&run_ok(&[], "read", &[fx.path_str(), "A1", "--raw"]));
    assert!(raw.get("formula").is_none());
}

// ---------------------------------------------------------------------------
// insert
// ---------------------------------------------------------------------------

#[test]
fn insert_applies_a1_map() {
    let fx = Fixture::new();
    run_ok(
        &[],
        "insert",
        &[
            fx.path_str(),
            r#"{"A1":"name","B1":"age","A2":"Alice","B2":30}"#,
        ],
    );
    let out = run_ok(&[], "read", &[fx.path_str(), "A1:B2"]);
    assert_eq!(
        parse_json(&out),
        json!([["name", "age"], ["Alice", 30.0]])
    );
}

#[test]
fn insert_rejects_range_keys() {
    let fx = Fixture::new();
    let (err, _) = run_err("insert", &[fx.path_str(), r#"{"A1:B2": 1}"#]);
    assert_eq!(err["kind"], "bad_address");
}

// ---------------------------------------------------------------------------
// whole column / row reads
// ---------------------------------------------------------------------------

#[test]
fn whole_column_read_trims_to_used_range() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "B1:B4", "[1, 2, 3, 4]"]);
    let out = run_ok(&[], "read", &[fx.path_str(), "B:B"]);
    assert_eq!(parse_json(&out), json!([1.0, 2.0, 3.0, 4.0]));
}

#[test]
fn whole_row_read_trims_to_used_range() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1:C1", "[10, 20, 30]"]);
    let out = run_ok(&[], "read", &[fx.path_str(), "1:1"]);
    assert_eq!(parse_json(&out), json!([10.0, 20.0, 30.0]));
}

// ---------------------------------------------------------------------------
// style / resize — we don't assert the styling itself (umya's read-back story
// is painful), just that the commands run cleanly and the sheet still reads.
// ---------------------------------------------------------------------------

#[test]
fn style_runs_cleanly() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1", "\"hi\""]);
    run_ok(
        &[],
        "style",
        &[
            fx.path_str(),
            "A1:C1",
            "--bold",
            "--italic",
            "--underline",
            "--font",
            "Arial",
            "--font-size",
            "14",
            "--color",
            "#FF0000",
            "--bg",
            "#FFEEDD",
            "--align",
            "center",
            "--valign",
            "middle",
            "--number-format",
            "0.00",
        ],
    );
    // File still readable.
    let out = run_ok(&[], "read", &[fx.path_str(), "A1"]);
    assert_eq!(parse_json(&out), json!("hi"));
}

#[test]
fn resize_cols_and_rows_run_cleanly() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1", "1"]);
    run_ok(&[], "resize-cols", &[fx.path_str(), "A:D", "15"]);
    run_ok(&[], "resize-rows", &[fx.path_str(), "1", "22"]);
    run_ok(&[], "resize-cols", &[fx.path_str(), "A", "--auto"]);
}

// ---------------------------------------------------------------------------
// --output / worksheet selection
// ---------------------------------------------------------------------------

#[test]
fn output_flag_writes_to_separate_file() {
    let fx = Fixture::new();
    let dst = fx.path.with_file_name("copy.xlsx");
    run_ok(&[], "edit", &[fx.path_str(), "A1", "42", "-o", dst.to_str().unwrap()]);
    assert!(dst.exists());
    // Source unchanged.
    let src = run_ok(&[], "read", &[fx.path_str(), "A1"]);
    assert_eq!(parse_json(&src), Value::Null);
    // Dest has the edit.
    let out = run_ok(&[], "read", &[dst.to_str().unwrap(), "A1"]);
    assert_eq!(parse_json(&out), json!(42.0));
}

#[test]
fn worksheet_by_index_works() {
    let fx = Fixture::new();
    run_ok(&[], "edit", &[fx.path_str(), "A1", "1", "-w", "0"]);
    let out = run_ok(&[], "read", &[fx.path_str(), "A1", "-w", "Sheet1"]);
    assert_eq!(parse_json(&out), json!(1.0));
}

// ---------------------------------------------------------------------------
// error model
// ---------------------------------------------------------------------------

#[test]
fn bad_range_errors_with_parse_range_kind() {
    let fx = Fixture::new();
    let (err, code) = run_err("read", &[fx.path_str(), "A:3"]);
    assert_eq!(err["kind"], "parse_range");
    assert_eq!(code, 1);
}

#[test]
fn shape_mismatch_errors_cleanly() {
    let fx = Fixture::new();
    let (err, _) = run_err("edit", &[fx.path_str(), "A1:C1", "[1, 2]"]);
    assert_eq!(err["kind"], "shape_mismatch");
}

#[test]
fn missing_sheet_errors_cleanly() {
    let fx = Fixture::new();
    let (err, _) = run_err("read", &[fx.path_str(), "A1", "-w", "Nope"]);
    assert_eq!(err["kind"], "sheet_not_found");
}

#[test]
fn invalid_json_errors_cleanly() {
    let fx = Fixture::new();
    let (err, _) = run_err("edit", &[fx.path_str(), "A1", "not json"]);
    assert_eq!(err["kind"], "parse_json");
}
