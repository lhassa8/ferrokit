# Controls and forms

Every control binds to a signal both ways: the user's change sets the
signal, and setting the signal changes the control. A control's write
reaches its signal after the current callback returns.

## Text

```python
import ferrokit as fk

title, password, query = fk.Signal(""), fk.Signal(""), fk.Signal("")
city = fk.Signal("")
submitted = fk.Signal("")

view = fk.vstack(
    fk.text_field(title, "Title", on_submit=lambda: submitted.set(title.get())),
    fk.secure_field(password, "Password"),
    fk.search_field(query, "Search"),
    fk.combo_box(city, ["Lisbon", "Lima", "Lyon"], placeholder="City"),
    fk.text(lambda: f"Submitted: {submitted.get()}"),
).padding(16)
```

`on_submit` runs on Return; `on_commit` when the field loses focus too.
`on_arrows` takes ↑ and ↓ while typing, for a field that filters a list
and moves its selection.

## Choices

`picker`, `segmented` and `radio_group` take options as labels, as
(label, value) pairs or as a {label: value} mapping; the signal holds the
value, compared with `==`.

```python
import ferrokit as fk

size = fk.Signal("m")
units = fk.Signal("metric")
shipping = fk.Signal(2)
view = fk.vstack(
    fk.picker(size, [("Small", "s"), ("Medium", "m"), ("Large", "l")]),
    fk.segmented(units, [("Metric", "metric"), ("Imperial", "imperial")]),
    fk.radio_group(shipping, {"Standard": 2, "Express": 1}),
    fk.text(lambda: f"{size.get()}, {units.get()}, {shipping.get()} days"),
    align="start",
).padding(16)
```

## Switches, numbers, dates and colours

```python
import datetime
import ferrokit as fk

wifi, sync = fk.Signal(True), fk.Signal(False)
volume, copies = fk.Signal(0.5), fk.Signal(1.0)
due = fk.Signal(datetime.datetime(2026, 12, 24, 9, 0))
alarm = fk.Signal(datetime.time(7, 30))
tint = fk.Signal("#3478f6")
stars = fk.Signal(3.0)

view = fk.vstack(
    fk.toggle("Wi-Fi", wifi),
    fk.checkbox("Sync", sync),
    fk.slider(volume, 0, 1, ticks=5).accessibility_label("Volume"),
    fk.hstack(fk.stepper(copies, 1, 10).accessibility_label("Copies"), fk.text(lambda: f"{copies.get():.0f} copies")),
    fk.date_picker(due, with_time=True).accessibility_label("Due"),
    fk.time_picker(alarm).accessibility_label("Alarm"),
    fk.color_well(tint).accessibility_label("Tint"),
    fk.rating(stars).accessibility_label("Rating"),
    align="start",
).padding(16)
```

## Buttons

`button` has a default (Return), a cancel (Escape) and a destructive form,
an SF Symbol, and AppKit's styles and sizes. `menu_button` shows a menu.

```python
import ferrokit as fk

said = fk.Signal("")
view = fk.vstack(
    fk.hstack(
        fk.button("Cancel", lambda: said.set("cancel"), cancel=True),
        fk.button("Save", lambda: said.set("save"), default=True),
    ),
    fk.button("Delete", lambda: said.set("delete"), destructive=True, symbol="trash"),
    fk.button("Refresh", lambda: said.set("refresh"), symbol="arrow.clockwise", style="borderless"),
    fk.menu_button("Sort", [
        fk.menu_item("By Name", lambda: said.set("name")),
        fk.menu_item("By Date", lambda: said.set("date")),
    ]),
    fk.text(said.get),
).padding(16)
```

## Forms

`form` lays out settings as Mac apps do: sections of labelled rows, grouped
(as System Settings) or in two columns (as a classic Settings window). A row's
label is its control's name for VoiceOver too.

```python
import ferrokit as fk

name = fk.Signal("Ada")
theme = fk.Signal("system")
updates = fk.Signal(True)

view = fk.form([
    fk.section("Account", [
        fk.form_row("Name:", fk.text_field(name)),
    ]),
    fk.section("Appearance", [
        fk.form_row("Theme:", fk.picker(theme, [("System", "system"), ("Light", "light"), ("Dark", "dark")])),
        fk.form_row("Updates:", fk.checkbox("Check automatically", updates), help="Once a day."),
    ], footer="Changes apply at once."),
], style="columns")
```

`group_box` puts content in a titled box, and `disclosure` shows or hides
it under a triangle.

```python
import ferrokit as fk

open_ = fk.Signal(False)
view = fk.vstack(
    fk.group_box("Network", fk.text("Connected").padding(8)),
    fk.disclosure("Advanced", open_, lambda: fk.text("Proxy: none").padding(8)),
).padding(16)
```

## Naming controls for VoiceOver

A control with a title (a button, a checkbox) is named by it. A field,
slider or picker has no title of its own: put it in a `form_row`, or give it
`.accessibility_label(...)`. `testing.ax_audit()` lists the controls
VoiceOver can't name; [Testing and shipping](10-testing-and-shipping.md)
runs it.
