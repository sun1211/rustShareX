"""Summarises the Time Profiler table that `xctrace export` writes (F7-03): samples per thread, the busiest frames, and when the
samples fall (seconds after the start of the recording). Usage: python3 -I F7-03-profile-summary.py <time-profile.xml> [top]"""
import collections
import sys
import xml.etree.ElementTree as ET

path = sys.argv[1]
top = int(sys.argv[2]) if len(sys.argv) > 2 else 12
root = ET.parse(path).getroot()
# xctrace writes an element once with an id and refers to it afterwards with ref: first collect every element that has an id
ids = {}
for e in root.iter():
    if e.get("id"):
        ids.setdefault(e.get("id"), e)


def resolve(e):
    """The element a ref points to (or the element itself)."""
    return ids.get(e.get("ref"), e) if e.get("ref") else e


threads = collections.Counter()
leaf = collections.Counter()
inclusive = collections.Counter()
seconds = collections.Counter()
samples = 0
for row in root.iter("row"):
    samples += 1
    thread = row.find("thread")
    label = resolve(thread).get("fmt", "?") if thread is not None else "?"
    # The thread name without the process and pid
    threads[label.split(" (")[0] if " (" in label else label] += 1
    when = row.find("sample-time")
    if when is not None:
        seconds[int(int(resolve(when).text) / 1e9)] += 1
    # The frames are the children of the tagged backtrace, innermost first
    stack = row.find("tagged-backtrace")
    frames = [resolve(f) for f in resolve(stack).findall("frame")] if stack is not None else []
    # The innermost frame, then every distinct frame of the stack once
    if frames:
        leaf[frames[0].get("name")] += 1
    for name in {f.get("name") for f in frames}:
        inclusive[name] += 1
print("samples:", samples)
print("threads:", threads.most_common(8))
print("seconds with samples:", sorted(seconds.items())[:40])
print("leaf frames:")
for name, count in leaf.most_common(top):
    print("  %5d  %s" % (count, name))
print("inclusive frames:")
for name, count in inclusive.most_common(top + 8):
    print("  %5d  %s" % (count, name))
