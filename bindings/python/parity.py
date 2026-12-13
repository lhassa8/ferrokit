"""Checks PARITY.md lists exactly the modules in crates/ferrokit/API.md.

    python parity.py --check   # exit 1 on a difference
    python parity.py           # a summary by status
"""
import collections
import os
import re
import sys

STATUSES = ("bound", "partial", "not yet", "not planned")
HERE = os.path.dirname(os.path.abspath(__file__))
API = os.path.join(HERE, "..", "..", "crates", "ferrokit", "API.md")


def api_modules():
    return [m.group(1).replace("`", "") for m in re.finditer(r"^## (.+)$", open(API).read(), re.M)]


def parity():
    rows = {}
    for line in open(os.path.join(HERE, "PARITY.md")):
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) >= 2 and line.startswith("| ") and cells[0] not in ("Module", "---"):
            rows[cells[0]] = cells[1]
    return rows


def main():
    api, rows = api_modules(), parity()
    missing = [m for m in api if m not in rows]
    extra = [m for m in rows if m not in api]
    bad = {m: st for m, st in rows.items() if st not in STATUSES}
    if "--check" in sys.argv:
        for m, st in bad.items():
            print(f"PARITY.md: {m!r} has status {st!r}: use one of {', '.join(STATUSES)}")
        for m in missing:
            print(f"PARITY.md: no row for API.md's {m!r}")
        for m in extra:
            print(f"PARITY.md: {m!r} isn't in API.md")
        sys.exit(1 if missing or extra or bad else 0)
    counts = collections.Counter(s.split()[0] if s.startswith("planned") else s for s in rows.values())
    print(f"{len(api)} modules: " + ", ".join(f"{n} {s}" for s, n in counts.most_common()))


if __name__ == "__main__":
    main()
