# Ferrokit for Python: native Mac apps from Python

<!-- description: Ferrokit for Python builds native Mac apps from Python: every view a real AppKit control (NSTableView, NSTextView, NSSplitView), updated in place by signals, with Arrow-backed tables of millions of rows and a command that bundles, notarises and ships. -->

Ferrokit for Python is the same framework with a Python API: every view a
real AppKit control, built once and updated in place by signals. The engine
is Rust, compiled into the `ferrokit` wheel; the app is plain Python.

**Status:** an alpha on PyPI (`pip install --pre ferrokit`); the API may
still change between alphas
([stability](https://github.com/lhassa8/ferrokit/blob/main/bindings/python/STABILITY.md)).
The code is in
[`bindings/python`](https://github.com/lhassa8/ferrokit/tree/main/bindings/python).
Without `--pre`, pip answers that there's no matching distribution: the
package is there, but so far only as alphas.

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

## What it's for

- **Mac apps over Python code and data:** a Polars, pandas or pyarrow frame
  goes straight into a native `NSTableView`; millions of rows scroll
  smoothly, because cells are read from Arrow memory in Rust, not by calling
  Python per cell. `fk.show(frame)` opens one from a script or a notebook.
- **Apps that should be Mac apps:** documents with Open Recent and Save,
  sidebars, inspectors, toolbars, Settings, Liquid Glass, Quick Look, Share,
  notifications, menu-bar extras, VoiceOver, spell check and input methods.
- **asyncio and threads:** `fk.spawn_local` runs coroutines in the app's run
  loop; `fk.spawn` and `fk.stream` run work on background threads and hand
  results back to the main thread (a model's tokens, a query's rows).
- **Shipping:** `ferrokit new`, `run`, `check` (the app's self-checks),
  `bundle` (a `.app` through Briefcase), `bundle --notarize`, Sparkle
  updates (`ferrokit appcast`), and `bundle --app-store` (sandboxed,
  universal, in a `.pkg`).

Mac only, macOS 15 or later, Python 3.11 or later (one abi3 wheel; the
free-threaded build works too).

## How to

- [A native Mac app in Python, without Qt, Tkinter or a web view](python-native-mac-app.md)
- [A pandas or Polars data frame with a million rows in a Mac window](python-dataframe-window.md)
- [Shipping a Python app to the Mac App Store](python-mac-app-store.md)
- [Ferrokit, PyObjC, Toga, PySide, Tkinter: which for a Mac app in Python?](python-compare.md)

## The guide

Every example in the guide runs as a test and passes mypy, so it can't
drift from the API.

{{#include python/guide/README-list.md}}

## For AI coding agents

- [`AGENTS.md` for Python apps](https://lhassa8.github.io/ferrokit/python/AGENTS.md): the rules, the
  commands and the self-check pattern (`ferrokit new` writes it into every
  app).
- [`API.md` for Python](https://lhassa8.github.io/ferrokit/python/API.md): every public function and class,
  with its signature and docs.
- [`llms-python-full.txt`](llms-python-full.txt): both in one file.
