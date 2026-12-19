# Reads a perf file and prints, per hotkey press, the gaps between the six capture marks (first occurrence of each name after the press)
import re, sys, statistics as st
ORDER = ["hotkey_pressed", "hotkey_received", "grab_started", "grab_done", "overlay_window_created", "overlay_first_frame"]
presses, cur = [], None
for line in open(sys.argv[1], encoding="utf-8"):
    m = re.match(r"\[perf\] \+([0-9.]+)ms (\w+)", line)
    if not m:
        continue
    t, name = float(m.group(1)), m.group(2)
    if name == "hotkey_pressed":
        cur = {"hotkey_pressed": t, "win_created": []}
        presses.append(cur)
    elif cur is not None and name in ORDER:
        # Keep the first mark of each name; a second overlay_window_created is the second display's window
        if name == "overlay_window_created":
            cur["win_created"].append(t)
        cur.setdefault(name, t)
rows = []
print("press | pressed→received | received→grab_started | grab (started→done) | done→window_created | created→first_frame | TOTAL pressed→first_frame | last window created (display 2)")
for i, p in enumerate(presses, 1):
    if not all(k in p for k in ORDER):
        print(i, "incomplete", p); continue
    g = [p[ORDER[j + 1]] - p[ORDER[j]] for j in range(5)]
    tot = p["overlay_first_frame"] - p["hotkey_pressed"]
    rows.append(g + [tot])
    print(f"{i:>5} | " + " | ".join(f"{x:7.1f}" for x in g) + f" | {tot:7.1f} | {max(p['win_created']) - p['hotkey_pressed']:7.1f}  (ms)")
names = ["pressed→received", "received→grab_started", "grab", "done→window_created", "created→first_frame", "TOTAL"]
print()
for j, n in enumerate(names):
    col = sorted(r[j] for r in rows)
    print(f"{n:<24} min {col[0]:7.1f}  median {st.median(col):7.1f}  max {col[-1]:7.1f}")
tot = sorted(r[5] for r in rows)
print(f"\nT3e (hotkey_pressed → overlay_first_frame), {len(rows)} presses: min {tot[0]:.1f} / p50 {st.median(tot):.1f} / max {tot[-1]:.1f} ms; gate 150 hard, goal 100")
