# xlsx-evals

Compares two approaches to reading and editing `.xlsx` files from an LLM agent:

- **`xlsx-cli`** — the `agent-xlsx` binary (JSON in / JSON out).
- **`python`** — Python with `openpyxl` (and optionally `pandas`), via `uv run`.

Each task runs as Claude Code (`claude -p`) in a fresh temp dir, with a
system-prompt appendix describing the approach. Token counts, wall time,
turns, cost, and a cell+style diff against a golden file are recorded to
JSONL.

## Layout

```
evals/
  pyproject.toml            uv project, openpyxl dep
  seed.py                   generates tasks/*/ (input.xlsx, golden.xlsx, prompt.txt, task.json)
  run.py                    spawns `claude -p` per (task × agent × model × rep), writes JSONL
  report.py                 aggregates JSONL → median table
  check.py                  openpyxl-based cell + style diff
  agents/{xlsx_cli,python}.md   per-agent system-prompt appendix
  tasks/…                   seed tasks (see below)
  results/*.jsonl
```

## Prerequisites

- `uv` on PATH
- `claude` CLI on PATH, authenticated
- `agent-xlsx` on PATH (`~/.claude/skills/agent-xlsx/install.sh ~/.local/bin`)

## Running

```bash
cd evals
uv run seed.py                                    # one-time — generate tasks
uv run run.py -n 3 --timeout 240                  # all tasks × both agents × haiku
uv run run.py --model claude-sonnet-4-6 -n 3      # sweep another model
uv run report.py results/run-<ts>.jsonl           # summary table
```

Flags for `run.py`:
- `--task NAME` (repeatable) — subset of tasks; default all.
- `--agent {xlsx-cli,python}` (repeatable) — default both.
- `--model ID` (repeatable) — default `claude-haiku-4-5`.
- `-n N` — reps per (task, agent, model). Use 3–5 for variance.
- `--max-turns N` — default 20.
- `--timeout SECS` — per-run cap.

## Seed tasks

7 tasks spanning the axes that should separate the two approaches:

| Task | What it tests |
| --- | --- |
| `edit_sparse` | Set a cell + append a row. Baseline sparse edit. |
| `edit_formula_totals` | Add a row with a SUMPRODUCT formula. |
| `style_header` | Bold + bg + color + alignment on row 1. |
| `bulk_filter_bold` | Scan 50 rows, bold rows matching a predicate. |
| `moving_avg` | Compute trailing 7-day avg into a new column with number format. |
| `conditional_color` | Color cells based on sign of value. |
| `reorder_cols` | Reorder 4 columns (header + data together). |

Add more by editing `seed.py` and re-running it.

## Things worth knowing / deciding before trusting the numbers

- **Goldens are openpyxl-generated.** Eyeball a few (`open
  tasks/*/golden.xlsx`) before running at scale. A wrong golden will
  silently penalise both agents equally, but you want to be sure.
- **`reorder_cols` is the strictest golden.** The task says "keep exactly 4
  columns in A-D". If an agent leaves the old columns in E-H, it'll fail —
  that's intended.
- **Formulas are not evaluated.** `check.py` compares formula strings, not
  computed values. Matches the real-world constraint: neither `agent-xlsx`
  nor openpyxl has a calc engine, so the test judges whether the model
  produced the *right formula*.
- **Style checks are opt-in per task** via `check_styles` in `task.json`.
  Tasks that don't style anything skip the style diff. Colors are normalized
  to 6 hex chars (alpha stripped) in `check.py`.
- **`--permission-mode bypassPermissions`** is used so Claude Code doesn't
  prompt mid-run. Review `run.py` if you want a different mode.
- **Tokens come from Claude Code's JSON output** (`usage.input_tokens`,
  `usage.output_tokens`, `cache_read_input_tokens`,
  `cache_creation_input_tokens`). Cache reads are recorded separately so
  you can see whether the system-prompt appendix is being cached across
  runs.
- **The `python` agent uses `uv run --with openpyxl python ...`.** First
  invocation in a fresh temp dir will resolve/install openpyxl, which
  inflates wall time on the first rep. Pre-warming the uv cache (`uv pip
  install openpyxl` into any env) avoids this penalty.
- **Randomness.** `seed.py` uses fixed seeds for reproducibility. Re-running
  `seed.py` will regenerate the same inputs/goldens.

## Adding a task

1. Add a `t_<name>()` function in `seed.py` following the pattern: build
   the input workbook, build the golden by mutating a loaded copy, and call
   `write_task(name, prompt, build_input, build_golden, check_styles=[...])`.
2. Append it to `TASKS_ALL`.
3. Re-run `uv run seed.py`.
4. Open the generated `golden.xlsx` and verify it matches what the prompt
   asks for.

## Interpreting results

`report.py` prints median values per `(task, agent, model)` group. For each
row: pass rate, wall seconds, input tokens, output tokens, turns, and
USD cost. Compare `xlsx-cli` vs `python` rows within the same task/model to
see which approach wins for that shape of work.
