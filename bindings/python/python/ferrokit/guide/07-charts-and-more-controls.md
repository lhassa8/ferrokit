# Charts and more controls

## Charts

Each chart takes a function returning its data, so it redraws when the
signals that function reads change. Bars and pies take {label: value}, (label,
value) pairs, or a two-column data frame; lines, areas and scatter plots
take series of (x, y) points.

```python
import ferrokit as fk

sales = fk.Signal({"Jan": 120.0, "Feb": 95.0, "Mar": 160.0, "Apr": 140.0})
view = fk.vstack(
    fk.bar_chart(sales.get, value_format="currency:USD", rules=[{"y": 130, "label": "Goal"}]),
    fk.pie_chart(sales.get, donut=True, value_format="currency:USD"),
    fk.button("April was better", lambda: sales.set({**sales.get(), "Apr": 210.0})),
).padding(12)
```

```python
import math
import ferrokit as fk

view = fk.vstack(
    fk.line_chart(lambda: {
        "sine": [(x / 10, math.sin(x / 10)) for x in range(63)],
        "cosine": [(x / 10, math.cos(x / 10)) for x in range(63)],
    }, value_format=2, zoomable=True),
    fk.area_chart(lambda: {"load": [(h, 20 + 15 * math.sin(h / 3)) for h in range(24)]}),
    fk.scatter_chart(lambda: [("points", [(1, 2), (2, 3.5), (3, 2.8), (4, 5.1)], "orange")]),
).padding(12)
```

Also: `histogram` (values in bins), `sparkline` (a small line without
axes), `heatmap` ((row, column, value) cells) and `stacked_bar_chart`
(several series per bar, stacked or `grouped`). Every chart takes
`selection` (the picked bar or point), `x_selection`, `x_range` with
`zoomable`, `colors`, `legend` and `exportable` (a file name for the context
menu's Export).

```python
import random
import ferrokit as fk

rng = random.Random(7)
picked: fk.Signal[int | None] = fk.Signal(None)
view = fk.vstack(
    fk.histogram(lambda: [rng.gauss(50, 12) for _ in range(500)], bins=20),
    fk.stacked_bar_chart(lambda: {"Q1": [3, 5, 2], "Q2": [4, 6, 3]}, series_names=["North", "South", "West"],
                         selection=picked),
    fk.sparkline(lambda: [3, 5, 4, 6, 8, 7, 9]).height(30),
).padding(12)
```

## Tabs, radio groups, tokens and gauges

```python
import ferrokit as fk

page = fk.Signal("general")
tags = fk.Signal(["rust", "python"])
level = fk.Signal(0.7)
folder = fk.Signal("/Applications")

view = fk.tabs(page, [
    ("General", "general", fk.vstack(
        fk.token_field(tags, suggestions=["rust", "python", "swift", "mac"]).accessibility_label("Tags"),
        fk.gauge(level.get, 1.0, warning=0.8, critical=0.95),
        fk.progress(None, spinner=True),
        fk.link("Ferrokit on GitHub", "https://github.com/lhassa8/ferrokit"),
    ).padding(12)),
    ("Files", "files", fk.path_control(folder).padding(12)),
])
```

## Drawing your own

`canvas(draw)` is a view drawn by a function, redrawn when the signals it
reads change. It hears the pointer (`on_hover`, `on_click`, `on_drag`,
`on_scroll`) in its own coordinates, and `description` names it for
VoiceOver.

```python
import ferrokit as fk

done = fk.Signal(0.65)

def ring(p: fk.Painter) -> None:
    cx, cy = p.width / 2, p.height / 2
    r = min(cx, cy) - 8
    p.stroke_circle(cx, cy, r, "quaternary_fill", width=10)
    p.stroke_arc(cx, cy, r, 0, 360 * done.get(), "green", width=10)
    p.text(cx, cy - 8, f"{done.get():.0%}", size=16, bold=True, align="center")

view = fk.vstack(
    fk.canvas(ring, description=lambda: f"{done.get():.0%} done", min_size=(120, 120)),
    fk.slider(done, 0, 1).accessibility_label("Done"),
).padding(16)
```
