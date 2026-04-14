"""Aggregate a results JSONL into a padded markdown table.

Columns: python absolute values, xlsx-cli shown as relative diff vs python.
"""
from __future__ import annotations
import argparse
import json
import statistics as st
from collections import defaultdict
from pathlib import Path


def med(xs):
    xs = [x for x in xs if x is not None]
    return st.median(xs) if xs else None


def agg(rs: list[dict]) -> dict:
    if not rs:
        return {"fail": None, "time": None, "tokens": None, "turns": None}
    fails = sum(1 for r in rs if not r["ok"])
    tokens = [
        (r.get("input_tokens") or 0) + (r.get("output_tokens") or 0)
        for r in rs
        if r.get("input_tokens") is not None or r.get("output_tokens") is not None
    ]
    return {
        "fail": fails,
        "time": med([r["wall_s"] for r in rs]),
        "tokens": med(tokens) if tokens else None,
        "turns": med([r["turns"] for r in rs]),
    }


def fmt_abs(v, spec):
    return "-" if v is None else format(v, spec)


def rel_pct(cli, py):
    """cli as signed percent relative to py. '+12%' / '-8%' / '0%'."""
    if cli is None or py is None:
        return "-"
    if py == 0:
        return "+inf%" if cli > 0 else "0%"
    pct = (cli - py) / py * 100
    sign = "+" if pct > 0 else ("-" if pct < 0 else "")
    return f"{sign}{abs(pct):.0f}%"


def rel_int(cli, py):
    """cli as signed count delta vs py. '+1' / '-2' / '0'."""
    if cli is None or py is None:
        return "-"
    d = cli - py
    if d == 0:
        return "0"
    return f"{'+' if d > 0 else '-'}{abs(d)}"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("path")
    args = ap.parse_args()
    rows = [json.loads(l) for l in Path(args.path).read_text().splitlines() if l.strip()]
    groups: dict[tuple, dict[str, list[dict]]] = defaultdict(lambda: defaultdict(list))
    for r in rows:
        groups[(r["task"], r["model"])][r["agent"]].append(r)

    headers = [
        "task", "model",
        "py-fail", "cli-fail",
        "py-time", "cli-time",
        "py-tokens", "cli-tokens",
        "py-turns", "cli-turns",
    ]
    right = {i for i in range(2, len(headers))}

    body: list[list[str]] = []
    for (task, model) in sorted(groups):
        by_agent = groups[(task, model)]
        py = agg(by_agent.get("python", []))
        cli = agg(by_agent.get("xlsx-cli", []))
        body.append([
            task,
            model,
            fmt_abs(py["fail"], "d"),
            rel_int(cli["fail"], py["fail"]),
            fmt_abs(py["time"], ".1f") + ("s" if py["time"] is not None else ""),
            rel_pct(cli["time"], py["time"]),
            fmt_abs(py["tokens"], ".0f"),
            rel_pct(cli["tokens"], py["tokens"]),
            fmt_abs(py["turns"], ".0f"),
            rel_pct(cli["turns"], py["turns"]),
        ])

    widths = [
        max(len(headers[i]), *(len(row[i]) for row in body) if body else (0,))
        for i in range(len(headers))
    ]

    def pad(val: str, i: int) -> str:
        return val.rjust(widths[i]) if i in right else val.ljust(widths[i])

    def sep(i: int) -> str:
        if i in right:
            return "-" * (widths[i] - 1) + ":"
        return "-" * widths[i]

    print("| " + " | ".join(pad(h, i) for i, h in enumerate(headers)) + " |")
    print("| " + " | ".join(sep(i) for i in range(len(headers))) + " |")
    for row in body:
        print("| " + " | ".join(pad(v, i) for i, v in enumerate(row)) + " |")


if __name__ == "__main__":
    main()
