# agent-xlsx

A small CLI for reading and editing `.xlsx` files, designed for agents. JSON
in, JSON out; A1 range notation everywhere; structured JSON errors on stderr.

> **📖 Full usage docs live in [`skills/agent-xlsx/SKILL.md`](skills/agent-xlsx/SKILL.md).**
> That file is the skill definition consumed by `npx skills add` and by
> Claude agents; it doubles as the human-readable reference.

## Install

```bash
# Latest release, to a dir on PATH
curl -fsSL https://raw.githubusercontent.com/carderne/agent-xlsx/main/install.sh \
    | bash -s -- ~/.local/bin
```

Supported targets: Apple Silicon macOS, x86_64 Linux, x86_64 Windows.


## As a Claude skill
```bash
npx skills add carderne/agent-xlsx
```

## As a pi package
```bash
pi install npm:agent-xlsx
```


## Quick taste

```bash
agent-xlsx create book.xlsx
agent-xlsx edit   book.xlsx A1:C1 '["name","age","city"]'
agent-xlsx edit   book.xlsx A2:C3 '[["Alice",30,"Berlin"],["Bob",42,"Paris"]]'
agent-xlsx read   book.xlsx A1:C3
# [["name","age","city"],["Alice",30.0,"Berlin"],["Bob",42.0,"Paris"]]
```

## Building from source

```bash
cargo build --release
cargo test
```
