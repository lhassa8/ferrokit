# Getting started

Ferrokit for Python needs macOS 15 or later and Python 3.11 or later (the
free-threaded 3.14t build works too). It's an alpha on PyPI, so pip needs
`--pre` (or the version) to install it, into a virtual environment:

```bash
python3 -m venv .venv && source .venv/bin/activate
pip install --pre ferrokit
```

A wheel file you built yourself installs the same way (`pip install
path/to/ferrokit-….whl`); `ferrokit bundle` then puts that file into the
app.

The quickest start is the `ferrokit` command, which makes a working app
with self-checks, then runs, checks and bundles it:

```bash
ferrokit new "My App"
```

```bash
cd my-app && ferrokit run
```

`ferrokit new "My App" --document` makes a document app instead (New,
Open…, Save, Open Recent, one window per file). [Testing and
shipping](10-testing-and-shipping.md) covers `check`, `bundle` and
`notarize`.

## A first app

```python
import ferrokit as fk

count = fk.Signal(0)

app = fk.App("Counter")
app.window(fk.Window("Counter", size=(320, 140), view=fk.vstack(
    fk.text(lambda: f"Clicked {count.get()} times"),
    fk.button("Click me", lambda: count.update(lambda n: n + 1)),
).padding(20)))
app.run()
```

What happens here:

- `fk.App` names the app. It gets the standard menu bar (the app menu,
  Edit, Window, Help) without asking.
- `fk.Window(..., view=...)` builds the window's views **once**. The
  `text` given a function reads `count`, so when `count` changes, that one
  `NSTextField` gets its new text. Nothing else is rebuilt. Most things a
  view shows work this way: a value, or a function of signals.
- `button` takes the function to run on click.
- `app.run()` starts AppKit's run loop and returns when the app quits. It's
  the last line of the program.

## The main thread

AppKit is single-threaded, and so is Ferrokit: views and signals belong to
the main thread, where `app.run()` runs your callbacks. Slow work (files,
the network, a model) goes to a background thread with `fk.spawn`, whose
result comes back to the main thread; [State](02-state.md) shows how. A
callback that blocks freezes the window.

## When something fails

An exception in a callback is printed with its traceback and the app goes
on, as a Mac app should. `App(on_error=...)` hears about each one, for your
own logging:

```python
import ferrokit as fk

def log(place: str, message: str) -> None:
    print(f"{place} failed:\n{message}")

app = fk.App("Careful", on_error=log)
app.window(fk.Window("Careful", size=(300, 100), view=fk.button("Fail", lambda: 1 / 0)))
app.run()
```

## Running a window from a script or a notebook

`fk.show(frame)` opens any data frame (Polars, pandas, pyarrow) in a
native window: every row, sortable, with search and a filter editor. In a
Jupyter notebook it opens in a separate process, so the kernel stays free.
It needs pyarrow, whichever frame you give it: `pip install pyarrow`.

```python
import pyarrow as pa
import ferrokit as fk

fk.show(pa.table({"city": ["Oslo", "Lima", "Pune"], "people": [709_000, 10_000_000, 7_000_000]}))
```
