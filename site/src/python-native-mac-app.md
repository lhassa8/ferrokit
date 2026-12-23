# A native Mac app in Python, without Qt, Tkinter or a web view

<!-- description: How to build a native Mac app in Python with Ferrokit: every control a real AppKit control (NSTableView, NSTextView, NSButton), state in signals, self-checks, and a signed .app from one command. No Qt, no Tkinter, no web view. -->

Install Ferrokit from PyPI and write the app in plain Python. Every control is AppKit's own: a table is an `NSTableView`, an editor an `NSTextView`, a button an `NSButton`. Nothing is drawn by Qt or Tk or shown in a web view, so the app looks and behaves like any other Mac app: Dark Mode, VoiceOver, keyboard navigation, spell check and input methods come with the controls.

```bash
pip install --pre ferrokit
```

`--pre` is needed: Ferrokit for Python is an alpha, and without it pip finds no release. It needs macOS 15 or later and Python 3.11 or later. The engine is Rust, compiled into the wheel; you don't need Rust.

## A first app

```python
import ferrokit as fk

items = fk.Signal(["Milk", "Eggs"])
draft = fk.Signal("")

def add() -> None:
    if draft.get().strip():
        items.set([*items.get(), draft.get().strip()])
        draft.set("")

app = fk.App("Shopping")
app.window(fk.Window("Shopping", size=(360, 260), view=fk.vstack(
    fk.hstack(fk.text_field(draft, "New item", on_submit=add), fk.button("Add", add)),
    fk.for_each(items.get, fk.text),
    fk.spacer(),
    fk.text(lambda: f"{len(items.get())} items"),
).padding(16)))
app.run()
```

Save it as `shopping.py` and run `python shopping.py`. The app has its name in the menu bar, an Edit menu that works in the text field, and ⌘Q.

There are no setters. `items` and `draft` are signals, and a view that reads a signal (the list, the count, the text field) updates itself when it changes. `add` only changes the data. Views are built once and updated in place; nothing is rebuilt on every change. [State](python/guide/02-state.md) covers signals, computed values and asyncio.

## Start from a project

```bash
ferrokit new "My App"
```

```bash
cd my-app && ferrokit run
```

That makes a small to-do app with a `pyproject.toml`, self-checks and an `AGENTS.md`, which tells a coding agent (Claude Code, Codex, Cursor) how a Ferrokit app is written and checked. `ferrokit new "My App" --document` makes a document app instead, with Open, Save, Revert and Open Recent.

From there, the [guide](python/guide/01-getting-started.md): [views and layout](python/guide/03-views-and-layout.md), [controls and forms](python/guide/04-controls-and-forms.md), [tables, outlines and editors](python/guide/05-tables-outlines-editors.md), and [menus, toolbars, sheets and documents](python/guide/06-app-shell.md).

## Let the app check itself

A Ferrokit app can test itself through its real controls. Run with `CHECK=all`, it finds its controls by the names VoiceOver reads, types into them, presses buttons and checks what happened:

```python checks
import os
import ferrokit as fk
from ferrokit import testing

items = fk.Signal(["Milk"])
draft = fk.Signal("")

def add() -> None:
    if draft.get().strip():
        items.set([*items.get(), draft.get().strip()])
        draft.set("")

view = fk.vstack(
    fk.hstack(fk.text_field(draft, "Item", on_submit=add).accessibility_label("New item"), fk.button("Add", add)),
    fk.for_each(items.get, fk.text),
    fk.text(lambda: f"{len(items.get())} items"),
).padding(12)

def checks() -> None:
    def act() -> None:
        testing.check("accessibility", not testing.ax_audit(), str(testing.ax_audit()))
        testing.edit("New item", "Eggs")
        fk.later(press)

    def press() -> None:
        testing.press("Add")
        fk.later(look)

    def look() -> None:
        testing.check("added", items.get() == ["Milk", "Eggs"], str(items.get()))
        testing.check("count-shown", testing.exists("2 items"), "the count updates in place")
        testing.finish()

    fk.later(act)

app = fk.App("Shopping")
app.window(fk.Window("Shopping", size=(320, 240), view=view))
app.run(on_launch=checks if os.environ.get("CHECK") == "all" else None)
```

`ferrokit check` runs them and fails unless every one passes; `ferrokit check --bundled` runs them inside the bundled app. See [Testing and shipping](python/guide/10-testing-and-shipping.md).

## Ship it

```bash
ferrokit bundle
```

makes `dist/My App.app` through Briefcase (Ferrokit writes the Briefcase project; you don't configure it). With a Developer ID certificate in `pyproject.toml`, `ferrokit bundle --notarize` signs the app, runs its self-checks in the bundle, notarises it and staples the ticket. `ferrokit appcast` adds each release to a Sparkle feed, so the app gets **Check for Updates…**. For the store, see [Shipping a Python app to the Mac App Store](python-mac-app-store.md).

A bundled app carries Python itself, so it's big: a new app is about 62 MB on disk and 19 MB zipped, for Apple silicon only (`universal = true` adds Intel).

## When to use something else

- **The app must also run on Windows, Linux or phones:** Ferrokit is Mac only. Toga, PySide or Tkinter run elsewhere; [the comparison](python-compare.md) goes through them.
- **You want a production-ready, long-standing toolkit:** Ferrokit for Python started in December 2026, is an alpha, and no one outside the project has shipped an app with it yet. PySide and Tkinter have been used for many years.
- **You want to call AppKit yourself:** [PyObjC](https://pyobjc.readthedocs.io/) gives you every Cocoa API. Ferrokit takes any `NSView` made with PyObjC, so you can mix the two.
- **The app is a page you share by link:** a web framework fits better than a desktop app.
