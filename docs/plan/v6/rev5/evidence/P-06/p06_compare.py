# P-06: one table of every gate row from the `--check` lines of up to three results folders (HEAD, BASE pass 1, BASE pass 2).
# usage: p06_compare.py <xtask binary> <budgets file> <name=folder> ...
import re, subprocess, sys

xt, budgets = sys.argv[1], sys.argv[2]
folders = [a.split("=", 1) for a in sys.argv[3:]]
line = re.compile(r"^(ok|FAIL|warn|skip)\s+(\S+?): (.*?)(?: \(scenario (\S+?); min ([\d.]+) / median ([\d.]+) / max ([\d.]+).*)?$")
table = {}
for name, folder in folders:
    # The check prints one line per gate row; its exit code is not needed here
    out = subprocess.run([xt, "resource", "--check", "--budget", budgets, "--out", folder], capture_output=True, text=True).stdout
    for raw in out.splitlines():
        m = re.match(r"^(ok|FAIL|warn|skip)\s+(\S+?):\s+(.*)$", raw)
        if not m:
            continue
        verdict, gid, rest = m.groups()
        med = re.search(r"min ([\d.]+) / median ([\d.]+) / max ([\d.]+)", rest)
        table.setdefault(gid, {})[name] = (verdict, float(med.group(2)) if med else None, float(med.group(1)) if med else None, float(med.group(3)) if med else None, rest)

names = [n for n, _ in folders]
print("| row | " + " | ".join(f"{n} (verdict, min / median / max)" for n in names) + " | pass-2 vs pass-1 |")
print("|---|" + "---|" * (len(names) + 1))
for gid in sorted(table):
    cells = []
    for n in names:
        v = table[gid].get(n)
        cells.append("not measured" if v is None or v[1] is None else f"{v[0]} {v[2]:g} / **{v[1]:g}** / {v[3]:g}")
    # The reproduction rule of V6 EC12 compares the two base passes by their medians
    delta = ""
    a, b = table[gid].get("base1"), table[gid].get("base2")
    if a and b and a[1] and b[1]:
        pct = (b[1] - a[1]) / a[1] * 100
        delta = f"{pct:+.1f} % ({'within 10 %' if abs(pct) <= 10 else 'MISSES 10 %'})"
    print(f"| {gid} | " + " | ".join(cells) + f" | {delta} |")
