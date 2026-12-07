"""One million-row frame as Polars, pandas and pyarrow, each in a native
table: what each costs to hand over (Arrow C stream), then quits."""
import os
import time

import pandas as pd
import polars as pl
import pyarrow as pa

import ferrokit as fk
from ferrokit import _ferrokit as raw

pl_df = pl.read_parquet(os.path.join(os.path.dirname(__file__), "..", "target", "sales.parquet"))
frames = {"polars": pl_df, "pandas": pl_df.to_pandas(), "pyarrow": pl_df.to_arrow()}
panes = []
for name, df in frames.items():
    before = len(raw._timings())
    t = time.perf_counter()
    panes.append(fk.vstack(fk.text(name, font="headline").padding(8), fk.table(df), spacing=0))
    took = (time.perf_counter() - t) * 1e3
    parts = ", ".join(f"{n} {ms:.1f}" for n, ms in raw._timings()[before:])
    print(f"{name:8} table() {took:7.1f} ms  ({parts})")


def done():
    raw._snapshot(os.environ.get("SNAP", "/tmp"))
    fk.quit()


app = fk.App("Sources")
app.window(fk.Window("Sources", size=(1500, 600), view=fk.hstack(*panes, spacing=1)))
app.run(on_launch=lambda: fk.later(done))
