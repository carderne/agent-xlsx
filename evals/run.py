"""Eval runner: (task × agent × model) × N runs, recorded to JSONL.

Each run spawns `claude -p` in a fresh temp dir seeded with the task's input
file, with a system-prompt appendix describing the chosen approach.
"""
from __future__ import annotations
import argparse
import json
import shutil
import subprocess
import tempfile
import time
import uuid
from pathlib import Path

from check import diff

ROOT = Path(__file__).parent
TASKS_DIR = ROOT / "tasks"
AGENTS_DIR = ROOT / "agents"
RESULTS_DIR = ROOT / "results"

AGENTS = {
    "xlsx-cli": {
        "system_file": "xlsx_cli.md",
        "preamble": (
            "You must use the `agent-xlsx` CLI for all .xlsx work. "
            "Do not use Python, openpyxl, or pandas."
        ),
        "allowed_tools": "Bash,Read",
    },
    "python": {
        "system_file": "python.md",
        "preamble": (
            "You must use Python with openpyxl (or pandas) for all .xlsx work. "
            "Do not use the `agent-xlsx` CLI. Use `uv run --with openpyxl python ...`."
        ),
        "allowed_tools": "Bash,Read,Write,Edit",
    },
}


def load_task(name: str) -> dict:
    d = TASKS_DIR / name
    meta = json.loads((d / "task.json").read_text())
    meta["dir"] = d
    meta["prompt"] = (d / "prompt.txt").read_text().strip()
    return meta


def build_system_prompt(agent_key: str) -> str:
    a = AGENTS[agent_key]
    skill = (AGENTS_DIR / a["system_file"]).read_text()
    return f"{a['preamble']}\n\n---\n\n{skill}"


def run_once(task: dict, agent_key: str, model: str, max_turns: int, timeout: int) -> dict:
    agent = AGENTS[agent_key]
    with tempfile.TemporaryDirectory(prefix="xlsx-eval-") as td:
        work = Path(td)
        shutil.copy(task["dir"] / task["input"], work / task["input"])
        system = build_system_prompt(agent_key)
        cmd = [
            "claude",
            "-p",
            task["prompt"],
            "--model", model,
            "--output-format", "json",
            "--append-system-prompt", system,
            "--allowed-tools", agent["allowed_tools"],
            "--max-turns", str(max_turns),
            "--permission-mode", "bypassPermissions",
        ]
        t0 = time.time()
        try:
            proc = subprocess.run(
                cmd, cwd=work, capture_output=True, text=True, timeout=timeout
            )
        except subprocess.TimeoutExpired:
            return {
                "ok": False, "error": "timeout", "wall_s": time.time() - t0,
                "input_tokens": None, "output_tokens": None, "cache_read": None,
                "cache_creation": None, "turns": None, "cost_usd": None,
                "mismatches": ["timeout"], "stderr": "",
            }
        wall = time.time() - t0
        stderr = proc.stderr or ""
        # Parse Claude Code JSON output
        resp = None
        try:
            resp = json.loads(proc.stdout)
        except json.JSONDecodeError:
            # last JSON line fallback
            for line in reversed(proc.stdout.strip().splitlines()):
                try:
                    resp = json.loads(line); break
                except Exception:
                    continue
        usage = (resp or {}).get("usage") or {}
        # Check output
        actual = work / task["input"]
        golden = task["dir"] / task.get("golden", "golden.xlsx")
        mism: list[str] = []
        if golden.exists() and actual.exists():
            try:
                mism = diff(str(actual), str(golden), check_styles=task.get("check_styles"))
            except Exception as e:
                mism = [f"diff-error: {e}"]
        elif not actual.exists():
            mism = ["output file missing"]
        return {
            "ok": proc.returncode == 0 and not mism,
            "returncode": proc.returncode,
            "wall_s": round(wall, 3),
            "input_tokens": usage.get("input_tokens"),
            "output_tokens": usage.get("output_tokens"),
            "cache_read": usage.get("cache_read_input_tokens"),
            "cache_creation": usage.get("cache_creation_input_tokens"),
            "turns": (resp or {}).get("num_turns"),
            "cost_usd": (resp or {}).get("total_cost_usd"),
            "mismatches": mism,
            "stderr": stderr[-2000:] if stderr else "",
        }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--task", action="append", help="task name(s); omit for all")
    ap.add_argument("--agent", action="append", choices=list(AGENTS), help="agent(s); omit for all")
    ap.add_argument("--model", action="append", default=None, help="model id(s)")
    ap.add_argument("-n", "--n", type=int, default=1)
    ap.add_argument("--max-turns", type=int, default=20)
    ap.add_argument("--timeout", type=int, default=240)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    tasks = args.task or sorted(p.name for p in TASKS_DIR.iterdir() if (p / "task.json").exists())
    agents = args.agent or list(AGENTS)
    models = args.model or ["claude-haiku-4-5"]

    RESULTS_DIR.mkdir(exist_ok=True)
    out_path = Path(args.out) if args.out else RESULTS_DIR / f"run-{int(time.time())}.jsonl"
    out_f = out_path.open("w")

    total = len(tasks) * len(agents) * len(models) * args.n
    i = 0
    for task_name in tasks:
        task = load_task(task_name)
        for agent in agents:
            for model in models:
                for rep in range(args.n):
                    i += 1
                    rid = uuid.uuid4().hex[:8]
                    print(f"[{i}/{total}] {task_name} · {agent} · {model} · rep{rep} ({rid})", flush=True)
                    r = run_once(task, agent, model, args.max_turns, args.timeout)
                    row = {
                        "id": rid, "task": task_name, "agent": agent,
                        "model": model, "rep": rep, **r,
                    }
                    out_f.write(json.dumps(row) + "\n"); out_f.flush()
                    tag = "OK" if r["ok"] else "FAIL"
                    print(f"    → {tag} wall={r['wall_s']}s in={r['input_tokens']} out={r['output_tokens']} turns={r['turns']}")
                    if r["mismatches"]:
                        print(f"    mism: {r['mismatches'][:3]}")
    out_f.close()
    print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
