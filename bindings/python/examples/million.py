"""A million sales rows in a native Mac window, from Python.

    python examples/million.py            # the app
    MEASURE=1 python examples/million.py  # the spike's timings, then quits

The data is a Polars frame (made once, cached as Parquet). The table reads
it through Arrow in Rust; Python only runs when the search text changes.
"""
import os
import sys
import time

T0 = time.perf_counter()

import polars as pl

import ferrokit as fk
from ferrokit import _ferrokit as raw

CACHE = os.path.join(os.path.dirname(__file__), "..", "target", "sales.parquet")
MEASURE = os.environ.get("MEASURE") == "1"


def sales(n=1_000_000):
    if os.path.exists(CACHE):
        return pl.read_parquet(CACHE)
    import numpy as np
    rng = np.random.default_rng(7)
    cities = np.array(["Oslo", "Lisbon", "Kyoto", "Austin", "Lagos", "Lima", "Perth", "Quebec", "Tallinn", "Hanoi"])
    products = np.array(["Kettle", "Lamp", "Chair", "Desk", "Rug", "Mug", "Clock", "Shelf"])
    df = pl.DataFrame({
        "order": np.arange(1, n + 1),
        "city": cities[rng.integers(0, len(cities), n)],
        "product": products[rng.integers(0, len(products), n)],
        "amount": np.round(rng.gamma(2.0, 40.0, n), 2),
        "placed": pl.datetime_range(pl.datetime(2024, 1, 1), pl.datetime(2026, 12, 1), "1m", eager=True)[:n],
    })
    os.makedirs(os.path.dirname(CACHE), exist_ok=True)
    df.write_parquet(CACHE)
    return df


df = sales()
T_DATA = time.perf_counter()
query = fk.Signal("")
selection: fk.Signal[list[int]] = fk.Signal([])
ticks = fk.Signal(0)
filter_ms: list[float] = []


@fk.computed
def rows():
    q = query.get().strip()
    if not q:
        return df
    t = time.perf_counter()
    out = df.filter(pl.col("city").str.contains(q, literal=True) | pl.col("product").str.contains(q, literal=True))
    filter_ms.append((time.perf_counter() - t) * 1e3)
    return out


@fk.computed
def by_product():
    agg = rows().group_by("product").agg(pl.col("amount").sum()).sort("product")
    return dict(zip(agg["product"].to_list(), agg["amount"].to_list()))


def status():
    sel = selection.get()
    n = rows().height
    return f"{n:,} of {df.height:,} orders" + (f"  ·  {len(sel)} selected" if sel else "")


view = fk.split(
    fk.vstack(
        fk.table(rows, selection=selection),
        fk.text(status, font="caption", color="secondary").padding(6),
        spacing=0,
    ),
    fk.vstack(
        fk.text("Sales by product", font="headline"),
        fk.text(lambda: f"updates: {ticks.get()}", font="caption", color="secondary"),
        fk.bar_chart(by_product),
        spacing=8,
    ).padding(16),
    position=900,
)


def measure():
    t = raw._timings()
    print(f"python start to data loaded {(T_DATA - T0) * 1e3:.0f} ms  ({df.height:,} rows)")
    for name, ms in t:
        print(f"{name:28} {ms:8.1f} ms")
    total, worst = raw._scroll_bench(200_000, 100)
    print(f"scroll 100 jumps over 200k   {total:8.1f} ms total, worst {worst:.1f} ms (budget 16.7)")
    # Callback cost: the search text changes -> Polars filter -> table and chart update.
    for q in ["Os", "Oslo", "La", "Lamp", ""]:
        s = time.perf_counter()
        query.set(q)
        print(f"query {q!r:8} -> {rows().height:>9,} rows, update {(time.perf_counter() - s) * 1e3:7.1f} ms")
    # A Python callback through a signal: set -> a mounted text's lambda
    # runs -> the NSTextField updates.
    s = time.perf_counter()
    for i in range(10_000):
        ticks.set(i)
    print(f"signal -> Python -> label    {(time.perf_counter() - s) * 1e6 / 10_000:8.2f} µs each")
    print(f"filter runs                  {len(filter_ms)} (one per query)")
    print(f"footprint                     {raw._footprint_mb():8.1f} MB")
    if os.environ.get("SNAP"):
        os.makedirs(os.environ["SNAP"], exist_ok=True)
        query.set("Lisbon")
        fk.later(lambda: selection.set([2, 3, 4]))

        def shot():
            raw._snapshot(os.environ["SNAP"])
            fk.quit()
        fk.later(lambda: fk.later(shot))
    else:
        fk.quit()


app = fk.App("Sales")
app.window(fk.Window("Sales", size=(1280, 760), view=view).toolbar_search(query))
app.run(on_launch=(lambda: fk.later(measure)) if MEASURE else None)
