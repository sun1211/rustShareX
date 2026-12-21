#!/usr/bin/env python3
"""Ledger counter for docs/plan/v6/rev7/TASKS.md (plan section 9.1 step 10, section 12.2).

    python3 -I docs/plan/v6/rev7/ledger.py           # print the counts, never writes
    python3 -I docs/plan/v6/rev7/ledger.py --write   # rewrite the Checkpoint table from the rows
    python3 -I docs/plan/v6/rev7/ledger.py --check   # exit 1 if the table differs from the rows or a total is not 188

Rule R8 of the plan: a gate prints how many items it checked; 0 checked is not a pass.
"""
import re
import sys
from pathlib import Path

LEDGER = Path(__file__).with_name("TASKS.md")
# A data row is a line that starts with a row id (plan section 10); the mapping table uses backticked ids and is skipped.
ROW = re.compile(r"^\| [A-Z]7?-\d+[a-z]? \|")
# Index (0-based, after splitting a row on ' | ') of the state cell in each Part's table.
STATE_CELL = {"A": 2, "B": 4, "C": 4, "D": 4}
STATES = ["BLOCKED", "DONE", "DROPPED", "IN PROGRESS", "NOT STARTED", "NOT VERIFIED", "PARKED", "PARTIAL", "STUCK"]
EXPECTED_TOTAL = 188


def count(text):
    """Return ({state: {part: n}}, rows checked)."""
    counts, part, rows = {}, None, 0
    for line in text.split("\n"):
        head = re.match(r"^## Part ([ABCD]) ", line)
        if head:
            part = head.group(1)
            continue
        if part and ROW.match(line):
            state = line[2:-2].split(" | ")[STATE_CELL[part]]
            hit = [s for s in STATES if state.startswith(s)]
            if not hit:
                sys.exit(f"unknown state cell in: {line[:60]}")
            counts.setdefault(hit[0], {}).setdefault(part, 0)
            counts[hit[0]][part] += 1
            rows += 1
    return counts, rows


def table(counts):
    """Render the Checkpoint table."""
    out = "| state | Part A | Part B | Part C | Part D (v7) |\n|---|---|---|---|---|\n"
    for state in sorted(counts):
        out += f"| {state} | " + " | ".join(str(counts[state].get(p, 0)) for p in "ABCD") + " |\n"
    tot = [sum(counts[s].get(p, 0) for s in counts) for p in "ABCD"]
    return out + "| **Total** | " + " | ".join(map(str, tot)) + " |\n"


def main():
    text = LEDGER.read_text()
    counts, rows = count(text)
    rendered = table(counts)
    print(rendered)
    print(f"rows checked: {rows}")
    block = re.search(r"(\| state \| Part A.*?\n\| \*\*Total\*\*[^\n]*\n)", text, re.S)
    if not block:
        sys.exit("no Checkpoint table found")
    if "--write" in sys.argv:
        LEDGER.write_text(text.replace(block.group(1), rendered, 1))
        print("Checkpoint table rewritten")
    if "--check" in sys.argv:
        if rows == 0 or rows != EXPECTED_TOTAL:
            sys.exit(f"FAIL: {rows} rows, expected {EXPECTED_TOTAL}")
        if block.group(1) != rendered:
            sys.exit("FAIL: the Checkpoint table does not match the rows (run with --write)")
        print("PASS: table matches the rows")


if __name__ == "__main__":
    main()
