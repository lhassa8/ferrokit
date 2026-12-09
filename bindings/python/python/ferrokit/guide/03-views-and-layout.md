# Views and layout

## Stacks, grids and splits

`vstack` and `hstack` lay their children out in a column or a row;
`spacing` and `align` adjust them. `spacer()` takes the space left over.

```python
import ferrokit as fk

view = fk.vstack(
    fk.hstack(fk.text("Inbox", font="headline"), fk.spacer(), fk.button("Compose", lambda: None)),
    fk.divider(),
    fk.text("No messages", color="secondary"),
    spacing=8, align="start",
).padding(16)
```

`grid` aligns cells in columns, as a settings form does; `align` sets a
column's alignment.

```python
import ferrokit as fk

name, email = fk.Signal(""), fk.Signal("")
view = fk.grid([
    [fk.text("Name:"), fk.text_field(name).accessibility_label("Name")],
    [fk.text("Email:"), fk.text_field(email).accessibility_label("Email")],
], align={0: "end"}).padding(16)
```

`split` puts panes side by side with draggable dividers (an `NSSplitView`);
`remember` keeps where the user left them, and `stacked=True` stacks them.

```python
import ferrokit as fk

view = fk.split(
    fk.text("List").padding(8),
    fk.text("Detail").padding(8),
    position=180, remember="guide.split",
)
```

`zstack` layers views; `scroll` makes tall content scroll.

```python
import ferrokit as fk

view = fk.scroll(fk.vstack(*[fk.text(f"Row {i}") for i in range(100)], align="start").padding(12))
```

## Modifiers

Each modifier returns a new view: sizes (`width`, `height`, `frame`,
`min_width`, `fill_width`, `fill_height`), `padding`, `font`, `color`,
`background`, `corner_radius`, `border`, `opacity`, `tooltip`. Those that
can change take a function too, and update in place.

```python
import ferrokit as fk

warning = fk.Signal(False)
view = fk.vstack(
    fk.text("Disk almost full")
      .font("headline")
      .color(lambda: "red" if warning.get() else "primary")
      .padding(12)
      .background("control_background")
      .corner_radius(8),
    fk.checkbox("Warn", warning),
).padding(16)
```

`disabled(when)` and `hidden(when)` take a bool or a function; a hidden view
takes no space.

```python
import ferrokit as fk

agreed = fk.Signal(False)
details = fk.Signal(False)
view = fk.vstack(
    fk.checkbox("I agree", agreed),
    fk.button("Continue", lambda: None).disabled(lambda: not agreed.get()),
    fk.checkbox("Show details", details),
    fk.text("Ferrokit 0.17, macOS 15 or later").hidden(lambda: not details.get()),
    align="start",
).padding(16)
```

## Lists and identity

`for_each(items, row, key=...)` keeps one view per item. When the list
changes, rows whose key is still there keep their views (and their state,
such as a checkbox's); new keys get new rows, and gone ones are removed.
Give a `key` that stays the same for an item.

```python
from dataclasses import dataclass, field
from itertools import count
import ferrokit as fk

_ids = count()


@dataclass
class Task:
    title: str
    done: fk.Signal[bool] = field(default_factory=lambda: fk.Signal(False))
    id: int = field(default_factory=lambda: next(_ids))


tasks = fk.Signal([Task("Write"), Task("Test")])
view = fk.vstack(
    fk.for_each(tasks.get, lambda t: fk.checkbox(t.title, t.done), key=lambda t: t.id),
    fk.button("Add", lambda: tasks.set([*tasks.get(), Task("Ship")])),
    align="start",
).padding(16)
```

`dynamic(build)` rebuilds a region from scratch whenever the signals
`build` reads change. It's the last resort: native views are cheapest
updated in place, and a rebuilt region loses its controls' state (focus,
scroll position).

```python
import ferrokit as fk

mode = fk.Signal("list")
view = fk.vstack(
    fk.segmented(mode, [("List", "list"), ("Grid", "grid")]),
    fk.dynamic(lambda: fk.text("A list") if mode.get() == "list" else fk.grid([[fk.text("A"), fk.text("B")]])),
)
```
