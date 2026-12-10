"""The standard controls and the full set of charts, in a trip budget: tabs,
a donut and stacked bars, an area chart over dates in dollars, a scatter
plot, a histogram, a heatmap, sparklines and threshold rules, radio
buttons, a token field, a rating, a gauge, a path control, a link and
tooltips. The port of the Rust `components` example (its demo tour isn't
ported).

    python -m ferrokit.examples.components             # the app
    CHECK=all python -m ferrokit.examples.components   # self-checks, then quits
"""
from __future__ import annotations

import math
import os
import tempfile
import time
from collections.abc import Callable

import ferrokit as fk
from ferrokit import testing as t

DAY = 86_400.0
START = 1_767_225_600.0  # 2026-01-01 00:00 UTC
USD = "currency:USD"

# What's selected and zoomed in the charts.
month: fk.Signal[int | None] = fk.Signal(None)
share: fk.Signal[int | None] = fk.Signal(None)
zoom: fk.Signal[tuple[float, float] | None] = fk.Signal(None)
day: fk.Signal[float | None] = fk.Signal(None)


def overview() -> fk.View:
    spending = [("Lodging", 1240.0), ("Food", 520.0), ("Transport", 410.0), ("Activities", 330.0)]
    months = [("Jan", [820.0, 240.0, 120.0]), ("Feb", [640.0, 260.0, 210.0]),
              ("Mar", [900.0, 310.0, 160.0]), ("Apr", [700.0, 280.0, 240.0])]
    return fk.hstack(
        fk.pie_chart(lambda: spending, donut=True, value_format=USD, colors=["indigo", "orange", "teal", "pink"],
                     selection=share, min_size=(320, 220)),
        fk.stacked_bar_chart(lambda: months, series_names=["Lodging", "Food", "Transport"], value_format=USD,
                             colors=["indigo", "orange", "teal"], rules=[{"y": 1300, "label": "Budget"}],
                             selection=month, min_size=(300, 220)),
        spacing=16,
    ).padding(4)


def trends() -> fk.View:
    # A balance falling over 90 days, and two moving averages.
    balance = [(START + d * DAY, 4200 - d * 31 + math.sin(d / 6) * 180) for d in range(90)]
    lodging = [(START + d * DAY, 40 + math.sin(d / 9) * 12) for d in range(90)]
    food = [(START + d * DAY, 22 + math.cos(d / 5) * 6) for d in range(90)]
    return fk.vstack(
        fk.area_chart(lambda: [("Balance", balance, "green")], value_format=USD, x_format="date",
                      rules=[{"y": 1500, "label": "Keep in reserve", "color": "orange"},
                             {"x": START + 59 * DAY, "label": "Flights", "color": "secondary"}],
                      zoomable=True, x_range=zoom, min_size=(560, 170)),
        fk.line_chart(lambda: [("Lodging", lodging, "indigo"), ("Food", food, "orange")], value_format=USD,
                      x_format="date", x_selection=day, min_size=(560, 170)),
        spacing=12,
    )


def rides() -> fk.View:
    points = [(12, 18), (30, 34), (5, 9.5), (48, 61), (22, 27), (65, 70), (9, 14), (40, 52)]
    return fk.scatter_chart(lambda: [("Rides", points, "purple")], x_format=0, value_format=USD, min_size=(560, 320))


def analysis() -> fk.View:
    """What rides cost, when the money went, and the week's trends."""
    costs = [8.0 + (i * 37) % 23 + ((i * 11) % 7) * 4.0 for i in range(60)]
    average = sum(costs) / len(costs)
    days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    # Week 3 has no Sunday yet: a missing cell.
    spent = [(f"W{week}", name, float(20 + (week * 13 + d * 29) % 90 + (60 if d >= 5 else 0)))
             for week in range(1, 9) for d, name in enumerate(days) if not (week == 3 and d == 6)]

    def trend(name: str, values: list[float], color: str) -> fk.View:
        return fk.hstack(
            fk.text(name).fill_width(),
            fk.sparkline(lambda: values, colors=[color], value_format=USD, min_size=(120, 24)),
            fk.text(f"${values[-1]:.0f}", font="body digits"),
            spacing=10,
        )

    return fk.vstack(
        fk.hstack(
            fk.histogram(lambda: costs, bins=6, value_format=USD, colors=["purple"],
                         rules=[{"x": average, "label": "Average"}], min_size=(280, 190)),
            fk.heatmap(lambda: spent, value_format=USD, colors=["teal"], min_size=(280, 190)),
            spacing=16,
        ),
        trend("Food per day", [22, 31, 18, 27, 40, 35, 44], "orange"),
        trend("Rides per day", [12, 9, 15, 7, 6, 5, 4], "purple"),
        spacing=10,
    ).padding(4)


# The trip's settings: the controls.
currency = fk.Signal("USD")
tags = fk.Signal(["Hiking", "Islands"])
stars = fk.Signal(4.0)
storage = fk.Signal(62.0)
folder = fk.Signal(tempfile.gettempdir())


def settings() -> fk.View:
    return fk.grid([
        [fk.text("Currency:"), fk.radio_group(currency, [("US dollar", "USD"), ("Euro", "EUR"), ("Yen", "JPY")], horizontal=True)],
        [fk.text("Tags:"), fk.token_field(tags, suggestions=["Hiking", "Hotels", "Islands", "Food", "Ferries"], placeholder="Add tags")],
        [fk.text("Rating:"), fk.rating(stars, 5).accessibility_label("Rating")],
        [fk.text("Photo storage:"), fk.hstack(
            fk.gauge(lambda: storage.get(), 100, warning=75, critical=90).accessibility_label("Photo storage"),
            fk.text(lambda: f"{storage.get():.0f}%", font="caption", color="secondary"),
        )],
        [fk.text("Export to:"), fk.path_control(folder).accessibility_label("Export folder")],
        [fk.text(""), fk.hstack(
            fk.link("Ferrokit guide", "https://github.com/lhassa8/ferrokit"),
            fk.spacer(),
            fk.button("Reset", lambda: stars.set(0.0)).tooltip("Clears the rating"),
        )],
    ], spacing=(10, 12), align={0: "end"}).padding(8)


page = fk.Signal(0)
pref = fk.Signal("general")

app = (
    fk.App("Components")
    .window(fk.Window("Trip budget", (700, 480), fk.vstack(
        fk.text("Lofoten, summer 2026", font="title2 bold"),
        fk.tabs(page, [("Overview", 0, overview()), ("Trends", 1, trends()), ("Rides", 2, rides()),
                       ("Settings", 3, settings()), ("Analysis", 4, analysis())], style="segmented"),
        spacing=12, align="start",
    ).padding(20)))
    .window(fk.Window("Preferences", (380, 200), fk.tabs(pref, [
        ("General", "general", fk.checkbox("Show totals in the menu bar", fk.Signal(True)).padding(12)),
        ("Sync", "sync", fk.text("Sync is off").padding(12)),
    ]).padding(16)))
)


# ---- self-checks ----

def after(ms: int, f: Callable[[], object]) -> None:
    fk.spawn(lambda: time.sleep(ms / 1000), lambda _: f())


def snap(name: str, w: fk.WindowRef) -> None:
    """Saves the app's windows under SNAP, when it's set."""
    d = os.environ.get("SNAP")
    if d:
        t.snapshot(f"{d}/components-{name}")


def drawing(prefix: str, w: fk.WindowRef) -> tuple[str, list[str]] | None:
    found = t.canvases(prefix, window=w)
    return found[0] if found else None


def size(prefix: str, w: fk.WindowRef) -> tuple[float, float]:
    _, _, cw, ch = t.canvas_info(prefix, window=w)[0]
    return cw, ch


def checks() -> None:
    ws = {w.title: w for w in fk.windows()}
    w, prefs = ws["Trip budget"], ws["Preferences"]
    problems = t.ax_audit(window=w) + t.ax_audit(window=prefs)
    t.check("accessibility", not problems, f"{problems}")
    before = next(l["value"] for l in t.level_indicators(window=w) if l["style"] == "continuous")
    page.set(3)
    storage.set(93.0)
    after(60, lambda: controls(w, prefs, before))


def controls(w: fk.WindowRef, prefs: fk.WindowRef, before: float) -> None:
    """Pokes each control as the user would. (What a control writes reaches
    its Python signal when the current callback returns, so the results are
    read a moment later, in `settled`.)"""
    snap("settings", w)
    # Tabs, segmented: a segmented control over a tabless tab view, both
    # ways bound to the page.
    tv = t.tab_view(window=w)
    radio_w = t.button_width("Euro", window=w)
    t.select_tab(1, window=w)
    t.select_tab(1, window=prefs)
    # Radio group: a click sets the value.
    t.click_button("Euro", window=w)
    # Token field: set from the signal, edits back, suggestions.
    shown = t.tokens(window=w)
    t.set_tokens(["Hiking", "Ferries"], window=w)
    offered = t.token_completions("f", window=w)
    # Rating (editable) and gauge (shown, with warning and critical).
    levels = {l["style"]: l for l in t.level_indicators(window=w)}
    t.set_level("rating", 2.0, window=w)
    # Path control: shows the folder; choosing a parent sets it.
    path, height = t.path_shown(window=w)
    t.choose_path("/Users", window=w)

    def settled() -> None:
        back = page.peek()
        t.check("tabs-segmented", tv["style"] == "segmented" and tv["segments"] == 5 and tv["selected"] == 3 and back == 1 and radio_w > 20,
                f"{tv}; choosing tab 1 sets the page to {back}; settings laid out ({radio_w} wide)")
        ptv = t.tab_view(window=prefs)
        tab_group = any(e["role"] == "AXTabGroup" for e in t.ax_elements(window=prefs))
        sync = "Sync is off" in t.labels(window=prefs)
        t.check("tabs-bordered", ptv["style"] == "bordered" and ptv["tabs"] == 2 and tab_group and sync and pref.peek() == "sync",
                f"{ptv}; a tab group to VoiceOver {tab_group}; the Sync pane shown {sync}; {pref.peek()!r}")
        edited = tags.peek()
        t.check("token-field", shown == ["Hiking", "Islands"] and edited == ["Hiking", "Ferries"] and offered == ["Food", "Ferries"],
                f"shows {shown}; edited to {edited}; completions for 'f' {offered}")
        rated = levels["rating"]
        t.check("rating", rated["value"] == 4.0 and stars.peek() == 2.0 and rated["editable"],
                f"shows {rated['value']}; click sets {stars.peek()}; editable {rated['editable']}")
        meter = levels["continuous"]
        t.check("gauge", before == 62.0 and meter["value"] == 93.0 and meter["warning"] == 75.0 and meter["critical"] == 90.0 and not meter["editable"],
                f"{before} → {meter}")
        shows = path is not None and os.path.realpath(path) == os.path.realpath(tempfile.gettempdir())
        t.check("path-control", shows and height >= 20 and str(folder.peek()) == "/Users",
                f"shows {path!r}, {height} pt tall; choosing /Users sets {folder.peek()!r}")
        link = t.link_info("Ferrokit guide", window=w)
        t.check("link", link == ("https://github.com/lhassa8/ferrokit", "AXLink", True), f"{link}")
        tip = t.tooltip_of("Reset", window=w)
        t.check("tooltip", tip == "Clears the rating", f"{tip!r}")
        picked = currency.peek()
        currency.set("JPY")
        page.set(0)

        def radios() -> None:
            yen, euro = t.is_on("Yen", window=w), t.is_on("Euro", window=w)
            t.check("radio-group", picked == "EUR" and yen is True and euro is False, f"click Euro → {picked}; set Yen → Yen on {yen}, Euro on {euro}")
            charts(w)
        after(60, radios)
    after(60, settled)


def charts(w: fk.WindowRef) -> None:
    snap("overview", w)
    donut = drawing("Donut chart", w)
    slices = 0 if donut is None else sum(1 for o in donut[1] if o.startswith("fill path"))
    t.check("chart-donut", donut is not None and slices == 4 and "4 slices" in donut[0] and "Lodging" in donut[0] and "$" in donut[0]
            and any("Total" in o for o in donut[1]), f"{donut and donut[0]!r}, {slices} slices")
    stacked = drawing("Stacked bar chart", w)
    ops = [] if stacked is None else stacked[1]
    segments = sum(1 for o in ops if o.startswith("fill rect") and o.endswith(("Indigo", "Orange", "Teal")) and "10x10" not in o)
    legend = all(any(n in o for o in ops) for n in ['"Lodging"', '"Food"', '"Transport"'])
    t.check("chart-stacked", segments == 12 and legend, f"{segments} segments (12); legend {legend}")
    # The budget rule: a red line across, labelled, read by VoiceOver.
    rule = (any(o.startswith("stroke path 2 points Red") for o in ops) and 'text "Budget" 11pt' in ops
            and stacked is not None and "Budget at $1,300" in stacked[0])
    t.check("chart-rule", rule, f"{stacked and stacked[0]!r}")
    # Clicking a bar selects its month; clicking the ring selects a slice.
    cw, ch = size("Stacked bar chart", w)
    # Mar, the third of four columns (past the axis labels).
    t.canvas_click("Stacked bar chart", 55 + (cw - 67) * 0.625, ch * 0.7, window=w)
    _, dh = size("Donut chart", w)
    # The ring's left edge, at nine o'clock: in Transport.
    t.canvas_click("Donut chart", 18, dh / 2, window=w)

    def selected() -> None:
        d = os.environ.get("SNAP")
        if d:
            with open(f"{d}/components-bars-selected.png", "wb") as f:
                f.write(t.canvas_png("Stacked bar chart", window=w) or b"")
        said = lambda prefix: (drawing(prefix, w) or ("", []))[0]  # noqa: E731
        bar_said, slice_said = said("Stacked bar chart"), said("Donut chart")
        picked = month.peek()
        t.canvas_click("Stacked bar chart", 2, 2, window=w)
        t.check("chart-select-slice", share.peek() == 2 and slice_said.endswith("; selected Transport ($410)"), f"{share.peek()}; {slice_said!r}")
        share.set(None)
        after(40, lambda: t.check("chart-select", picked == 2 and bar_said.endswith("; selected Mar ($1,370)") and month.peek() is None,
                                  f"clicked Mar → {picked}; VoiceOver {bar_said!r}; off the bars → {month.peek()}"))
    after(60, selected)
    images = sum(1 for label, role, _, _ in t.canvas_info(window=w) if role == "AXImage" and label)
    t.check("charts-voiceover", images == 9, f"{images} of 9 charts are images with a description")
    page.set(1)
    after(140, lambda: trend_checks(w))


def trend_checks(w: fk.WindowRef) -> None:
    snap("trends", w)
    area = drawing("Area chart", w)
    texts = [] if area is None else [o for o in area[1] if o.startswith("text")]
    months = all(any(o.startswith(f'text "{m}') for o in texts) for m in ["Jan", "Feb", "Mar"])
    money = any("$" in o for o in texts)
    filled = area is not None and any(o.startswith("fill path") and o.endswith("Green") for o in area[1])
    t.check("chart-area-dates", months and money and filled, f"month ticks {months}; dollar ticks {money}; filled {filled}; {texts}")
    label = "" if area is None else area[0]
    rules = area is not None and any(o.startswith("stroke path 2 points Orange") for o in area[1]) and any(
        o.startswith("stroke path 2 points Secondary") for o in area[1])
    t.check("chart-rules-dates", rules and "Keep in reserve at $1,500" in label and "Flights at " in label and label.endswith("2026"), label)
    line = drawing("Line chart", w)
    lops = [] if line is None else line[1]
    colours = any(o.startswith("stroke path") and o.endswith("Indigo") for o in lops) and any(o.startswith("stroke path") and o.endswith("Orange") for o in lops)
    legend = any('"Lodging"' in o for o in lops) and any('"Food"' in o for o in lops)
    t.check("chart-series-colours", colours and legend, f"series in their own colours {colours}; legend {legend}")

    # Pinch to zoom the area chart, scroll sideways along it, pinch out to
    # see it all; click the line chart to pick a day. (Each gesture's
    # change is read a tick later.)
    full = 89 * DAY
    cw, ch = size("Area chart", w)
    pinched = t.canvas_magnify("Area chart", 1.0, cw / 2, ch / 2, window=w)

    def zoomed_in() -> None:
        zoomed = zoom.peek()
        half = zoomed is not None and abs((zoomed[1] - zoomed[0]) / full - 0.5) < 0.01
        vertical = t.canvas_scroll("Area chart", 0, -40, cw / 2, ch / 2, window=w)
        moved = t.canvas_scroll("Area chart", -100, 0, cw / 2, ch / 2, window=w)

        def scrolled() -> None:
            now = zoom.peek()
            later = now is not None and zoomed is not None and now[0] > zoomed[0] and abs((now[1] - now[0]) - (zoomed[1] - zoomed[0])) < 1
            out = t.canvas_magnify("Area chart", -0.95, cw / 2, ch / 2, window=w)

            def zoomed_out() -> None:
                t.check("chart-zoom", pinched and half and not vertical and moved and later and out and zoom.peek() is None,
                        f"pinched {pinched}: half the days {half}; vertical passed on {not vertical}; sideways moved later {later}; pinched out → {zoom.peek()}")
                zoom.set((START + 10 * DAY, START + 20 * DAY))
                lw, lh = size("Line chart", w)
                t.canvas_click("Line chart", lw / 2, lh / 2, window=w)

                def picked() -> None:
                    d = day.peek()
                    midway = d is not None and abs((d - START) / DAY - 44.5) < 3 and (d - START) % DAY == 0
                    t.check("chart-select-x", midway, f"clicked the middle → day {None if d is None else (d - START) / DAY}")
                    after(80, to_rides)
                after(40, picked)
            after(40, zoomed_out)
        after(40, scrolled)
    after(40, zoomed_in)

    def to_rides() -> None:
        snap("trends-zoomed", w)
        page.set(2)

        def drawn() -> bool:
            s = drawing("Scatter chart", w)
            return s is not None and any(o.startswith("fill ellipse") for o in s[1])
        # A slow machine can take a while to draw the page.
        t.wait_until(3000, drawn, lambda _: rides_checks(w))


def rides_checks(w: fk.WindowRef) -> None:
    snap("rides", w)
    scatter = drawing("Scatter chart", w)
    dots = None if scatter is None else sum(1 for o in scatter[1] if o.startswith("fill ellipse") and o.endswith("Purple"))
    t.check("chart-scatter", dots == 8, f"{dots} dots (8); {scatter and scatter[0]!r}")
    # The zoom and day set before: drawn, and read by VoiceOver.
    area = drawing("Area chart", w)
    label = "" if area is None else area[0]
    ticks = 0 if area is None else sum(1 for o in area[1] if o.startswith(('text "Jan', 'text "Feb')))
    line = drawing("Line chart", w)
    marked = line is not None and any(o.startswith("stroke path 2 points Accent") for o in line[1])
    read = line is not None and "; selected x " in line[0]
    t.check("chart-zoom-drawn", "; showing x from Jan 1" in label and ticks >= 3 and marked and read,
            f"{label!r}; {ticks} day ticks; day marked {marked}, read {read}")
    zoom.set(None)
    page.set(4)
    after(160, lambda: analysis_checks(w))


def analysis_checks(w: fk.WindowRef) -> None:
    snap("analysis", w)
    # Histogram: 60 rides in bins on round dollars, the average marked.
    hist = drawing("Histogram", w)
    hops = [] if hist is None else hist[1]
    bars = sum(1 for o in hops if o.startswith("fill rect") and o.endswith("Purple"))
    hl = "" if hist is None else hist[0]
    average = 'text "Average" 11pt' in hops and any(o.startswith("stroke path 2 points Red") for o in hops)
    t.check("chart-histogram", 4 <= bars <= 8 and hl.startswith("Histogram of 60 values") and "$" in hl and "Average at $" in hl and average,
            f"{bars} bars; {hl}")
    # Heatmap: 8 weeks by 7 days, one cell missing, the scale above.
    heat = drawing("Heatmap", w)
    teal = [] if heat is None else [o for o in heat[1] if o.startswith("fill rect") and o.endswith("Teal")]
    cells = sum(1 for o in teal if " 10x10 " not in o)
    scale = sum(1 for o in teal if " 10x10 " in o)
    hm = "" if heat is None else heat[0]
    labels = heat is not None and all(any(n in o for o in heat[1]) for n in ['"Mon"', '"Sun"', '"W1"'])
    t.check("chart-heatmap", cells == 55 and scale == 5 and labels and hm.startswith("Heatmap, 7 rows by 8 columns"),
            f"{cells} cells (55), scale of {scale}; labels {labels}; {hm}")
    # Sparklines: a line and a dot each, no axes, a fixed height.
    sparks = t.canvases("Sparkline", window=w)
    shapes = all(any(o.startswith("stroke path 7 points") for o in ops) and sum(1 for o in ops if o.startswith("fill ellipse")) == 1
                 and not any(o.startswith("text") for o in ops) for _, ops in sparks)
    heights = [h for _, _, _, h in t.canvas_info("Sparkline", window=w)]
    first = sparks[0][0] if sparks else ""
    t.check("sparkline", len(sparks) == 2 and shapes and all(h == 24 for h in heights) and first == "Sparkline, 7 values from $18 to $44, last $44",
            f"{len(sparks)} sparklines; line and dot, no text {shapes}; heights {heights}; {first}")
    problems = t.ax_audit(window=w)
    t.check("analysis-accessibility", not problems, f"{problems}")

    def done() -> None:
        snap("analysis-later", w)
        failures = t.failures()
        t.check("no-failures", not failures, f"{failures}")
        t.finish()
    after(300, done)


if os.environ.get("CHECK", "") == "all":
    app.run(lambda: after(500, checks))
else:
    app.run()
