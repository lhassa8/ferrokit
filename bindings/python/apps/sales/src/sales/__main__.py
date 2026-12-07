"""The million-row viewer, as a packaged app: the data is made in memory."""
import numpy as np
import polars as pl

import ferrokit as fk


def sales(n=1_000_000):
    rng = np.random.default_rng(7)
    cities = np.array(["Oslo", "Lisbon", "Kyoto", "Austin", "Lagos", "Lima", "Perth", "Quebec", "Tallinn", "Hanoi"])
    products = np.array(["Kettle", "Lamp", "Chair", "Desk", "Rug", "Mug", "Clock", "Shelf"])
    return pl.DataFrame({
        "order": np.arange(1, n + 1),
        "city": cities[rng.integers(0, len(cities), n)],
        "product": products[rng.integers(0, len(products), n)],
        "amount": np.round(rng.gamma(2.0, 40.0, n), 2),
    })


df = sales()
query = fk.Signal("")


@fk.computed
def rows():
    q = query.get().strip()
    if not q:
        return df
    return df.filter(pl.col("city").str.contains(q, literal=True) | pl.col("product").str.contains(q, literal=True))


@fk.computed
def by_product():
    agg = rows().group_by("product").agg(pl.col("amount").sum()).sort("product")
    return dict(zip(agg["product"].to_list(), agg["amount"].to_list()))


view = fk.split(
    fk.vstack(
        fk.table(rows),
        fk.text(lambda: f"{rows().height:,} of {df.height:,} orders", font="caption", color="secondary").padding(6),
        spacing=0,
    ),
    fk.vstack(fk.text("Sales by product", font="headline"), fk.bar_chart(by_product), spacing=8).padding(16),
    position=760,
)

app = fk.App("Sales")
app.window(fk.Window("Sales", size=(1100, 700), view=view).toolbar_search(query))


def check():
    """FK_SNAP=<dir>: filter, save the window's image and quit (a self-check)."""
    import os
    from ferrokit import _ferrokit as raw
    os.makedirs(os.environ["FK_SNAP"], exist_ok=True)
    query.set("Kyoto")
    print(f"rows {rows().height:,}; footprint {raw._footprint_mb():.0f} MB", flush=True)

    def shot():
        raw._snapshot(os.environ["FK_SNAP"])
        fk.quit()
    fk.later(lambda: fk.later(shot))


import os
app.run(on_launch=(lambda: fk.later(check)) if os.environ.get("FK_SNAP") else None)
